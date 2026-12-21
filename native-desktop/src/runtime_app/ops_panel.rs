//! 24h 工业运行运维面板：资源燃料表（Token/费用消耗与三档阈值告警熔断）+ 版本槽零停机热更新与一键回滚。

use crate::bridge::{RuntimeBridge, check_ok_payload};
use crate::runtime_app::RuntimeDeskApp;
use crate::runtime_app::state::*;
use crate::theme::c;
use crate::widgets::{icon_label, micro_badge, status_dot};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, StyledExt};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, InteractiveElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use serde_json::{Value, json};

pub fn format_tokens_compact(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

pub fn alert_level_meta(level: &str) -> (&'static str, &'static str) {
    match level {
        "critical" => ("红线熔断", "critical"),
        "warn" => ("黄线预警", "warn"),
        _ => ("燃料充裕", "ok"),
    }
}

pub fn canary_status_label(st: &str) -> &'static str {
    match st {
        "healthy" => "稳定运行",
        "verifying" => "金丝雀验证中",
        "rolled_back" => "已自动回滚",
        _ => "基线直跑",
    }
}

impl RuntimeDeskApp {
    pub fn refresh_ops_telemetry(&mut self, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let u_res = bridge.call(RuntimeBridge::req_usage_overview()).await;
            let r_res = bridge.call(RuntimeBridge::req_card_releases_list(None)).await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(v) = u_res {
                    this.usage_overview = v.get("usage").cloned().unwrap_or(v);
                }
                if let Ok(v) = r_res {
                    this.card_releases = v["releases"].as_array().cloned().unwrap_or_default();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_ops_control_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fb = &self.usage_overview["fleet_budget"];
        let tok_lim = fb["daily_token_limit"]
            .as_u64()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "0".into());
        let cost_lim = fb["daily_cost_limit_usd"]
            .as_f64()
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "0".into());
        let warn_pct = fb["warn_pct"].as_u64().unwrap_or(70).to_string();
        self.fleet_budget_pause_on_limit = fb["pause_all_on_limit"].as_bool().unwrap_or(true);
        self.fleet_budget_tokens_input
            .update(cx, |s, cx| s.set_value(tok_lim, window, cx));
        self.fleet_budget_cost_input
            .update(cx, |s, cx| s.set_value(cost_lim, window, cx));
        self.fleet_budget_warn_input
            .update(cx, |s, cx| s.set_value(warn_pct, window, cx));
        self.active_modal = RuntimeModal::OpsControl;
        self.refresh_ops_telemetry(cx);
        cx.notify();
    }

    pub fn save_fleet_budget_settings(&mut self, cx: &mut Context<Self>) {
        let tok_lim = self
            .fleet_budget_tokens_input
            .read(cx)
            .value()
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        let cost_lim = self
            .fleet_budget_cost_input
            .read(cx)
            .value()
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0);
        let warn_pct = self
            .fleet_budget_warn_input
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .unwrap_or(70)
            .clamp(10, 95);
        let body = json!({
            "scope": "fleet",
            "daily_token_limit": tok_lim,
            "daily_cost_limit_usd": cost_lim,
            "warn_pct": warn_pct,
            "pause_on_limit": self.fleet_budget_pause_on_limit,
        });
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_budget_update(body)).await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Some(u) = v.get("usage") {
                            this.usage_overview = u.clone();
                        }
                        this.set_toast("全局资源燃料预算与告警阈值已保存", cx);
                    }
                    Err(e) => this.action_error = Some(format!("保存全局预算失败: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_room_budget_settings(&mut self, cx: &mut Context<Self>) {
        let Some(iid) = self.selected_instance_id.clone() else {
            return;
        };
        let tok_lim = self
            .room_budget_tokens_input
            .read(cx)
            .value()
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        let cost_lim = self
            .room_budget_cost_input
            .read(cx)
            .value()
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0);
        let warn_pct = self
            .room_budget_warn_input
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .unwrap_or(70)
            .clamp(10, 95);
        let spike_lim = self
            .room_budget_spike_input
            .read(cx)
            .value()
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        let body = json!({
            "scope": "instance",
            "instance_id": iid,
            "daily_token_limit": tok_lim,
            "daily_cost_limit_usd": cost_lim,
            "warn_pct": warn_pct,
            "round_token_spike_limit": spike_lim,
            "pause_on_limit": self.room_budget_pause_on_limit,
        });
        let bridge = self.bridge.clone();
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_budget_update(body)).await;
            let detail = bridge.call(RuntimeBridge::req_instance_detail(&iid)).await.ok();
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Some(u) = v.get("usage") {
                            this.usage_overview = u.clone();
                        }
                        this.set_toast("本房间资源预算与熔断阈值已保存", cx);
                    }
                    Err(e) => this.action_error = Some(format!("保存房间预算失败: {e}")),
                }
                if let Some(d) = detail {
                    this.current_detail = Some(d);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_card_hot_reload(&mut self, cx: &mut Context<Self>) {
        let bridge = self.bridge.clone();
        let selected_iid = self.selected_instance_id.clone();
        self.set_toast("正在检查待生效版本槽并执行零停机热刷新…", cx);
        cx.spawn(async move |this, cx| {
            let res = bridge.call(RuntimeBridge::req_card_hot_reload()).await;
            let cat = bridge.call(RuntimeBridge::req_catalog()).await.ok();
            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
            let rels = bridge.call(RuntimeBridge::req_card_releases_list(None)).await.ok();
            let det = if let Some(ref iid) = selected_iid {
                bridge.call(RuntimeBridge::req_instance_detail(iid)).await.ok()
            } else {
                None
            };
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(msg) = check_ok_payload(&v) {
                            this.action_error = Some(format!("热刷新失败: {msg}"));
                        } else {
                            let act_n = v["activated"].as_array().map(|a| a.len()).unwrap_or(0);
                            let def_n = v["deferred"].as_array().map(|a| a.len()).unwrap_or(0);
                            let msg = if act_n > 0 {
                                format!("已无感激活 {act_n} 张卡带新版本槽（在途轮次零中断）")
                            } else if def_n > 0 {
                                format!("{def_n} 张卡带正有在途轮次运行，将在本轮结束后自动切换新版本")
                            } else {
                                "所有卡带已处于最新版本，配置热刷新完成".into()
                            };
                            this.set_toast(msg, cx);
                        }
                    }
                    Err(e) => this.action_error = Some(format!("热刷新请求失败: {e}")),
                }
                if let Some(c) = cat {
                    this.catalog_cards = c["cards"].as_array().cloned().unwrap_or_default();
                }
                if let Some(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                if let Some(r) = rels {
                    this.card_releases = r["releases"].as_array().cloned().unwrap_or_default();
                }
                if let Some(d) = det {
                    this.current_detail = Some(d);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_card_rollback(
        &mut self,
        card_id: String,
        target_rev: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let bridge = self.bridge.clone();
        let selected_iid = self.selected_instance_id.clone();
        self.set_toast(format!("正在将卡带 `{card_id}` 回滚至上一稳定版本…"), cx);
        cx.spawn(async move |this, cx| {
            let res = bridge
                .call(RuntimeBridge::req_card_rollback_release(
                    &card_id,
                    target_rev.as_deref(),
                    Some("运行台操作者手动触发回滚"),
                ))
                .await;
            let cat = bridge.call(RuntimeBridge::req_catalog()).await.ok();
            let list = bridge.call(RuntimeBridge::req_instance_list()).await.ok();
            let rels = bridge.call(RuntimeBridge::req_card_releases_list(None)).await.ok();
            let det = if let Some(ref iid) = selected_iid {
                bridge.call(RuntimeBridge::req_instance_detail(iid)).await.ok()
            } else {
                None
            };
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(v) => {
                        if let Err(msg) = check_ok_payload(&v) {
                            this.action_error = Some(format!("回滚失败: {msg}"));
                        } else {
                            let cur = v["current_rev"].as_str().unwrap_or("-");
                            this.set_toast(format!("已将 `{card_id}` 无感回滚至 {cur}"), cx);
                        }
                    }
                    Err(e) => this.action_error = Some(format!("回滚请求失败: {e}")),
                }
                if let Some(c) = cat {
                    this.catalog_cards = c["cards"].as_array().cloned().unwrap_or_default();
                }
                if let Some(l) = list {
                    this.instances = l["instances"].as_array().cloned().unwrap_or_default();
                }
                if let Some(r) = rels {
                    this.card_releases = r["releases"].as_array().cloned().unwrap_or_default();
                }
                if let Some(d) = det {
                    this.current_detail = Some(d);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 首页顶部紧凑运维条：左侧资源燃料表（今日/7日消耗 + 预算进度 + 告警态），右侧版本槽热更新状态与一键刷新。
    pub fn render_ops_fuel_and_release_strip(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let u = &self.usage_overview;
        let today_tok = u["today"]["total_tokens"].as_u64().unwrap_or(0);
        let today_cost = u["today"]["est_cost_usd"].as_f64().unwrap_or(0.0);
        let d7_tok = u["last_7d"]["total_tokens"].as_u64().unwrap_or(0);
        let d7_cost = u["last_7d"]["est_cost_usd"].as_f64().unwrap_or(0.0);
        let pct_used = u["fleet_pct_used"].as_f64().unwrap_or(0.0);
        let alert_lvl = u["fleet_alert_level"].as_str().unwrap_or("ok");
        let (lvl_lbl, _) = alert_level_meta(alert_lvl);
        let (lvl_fg, lvl_bg, lvl_bd) = match alert_lvl {
            "critical" => (p.err, p.err_soft, p.err_border),
            "warn" => (p.warn, p.warn_soft, p.border),
            _ => (p.ok, p.ok_soft, p.ok_border),
        };
        let tok_lim = u["fleet_budget"]["daily_token_limit"].as_u64();
        let cost_lim = u["fleet_budget"]["daily_cost_limit_usd"].as_f64();
        let budget_txt = match (tok_lim, cost_lim) {
            (Some(t), Some(c_lim)) => format!("日限 {} / ${:.2}", format_tokens_compact(t), c_lim),
            (Some(t), None) => format!("日限 {} tok", format_tokens_compact(t)),
            (None, Some(c_lim)) => format!("日限 ${:.2}", c_lim),
            (None, None) => "未设硬上限".into(),
        };

        let pending_cnt = self
            .card_releases
            .iter()
            .filter(|r| r.get("pending_release").is_some_and(|v| v.is_object()))
            .count();
        let verifying_cnt = self
            .card_releases
            .iter()
            .filter(|r| r["canary_status"].as_str() == Some("verifying"))
            .count();
        let rolled_cnt = self
            .card_releases
            .iter()
            .filter(|r| r["canary_status"].as_str() == Some("rolled_back"))
            .count();
        let versioned_cnt = self
            .card_releases
            .iter()
            .filter(|r| r["current_rev"].as_str().is_some())
            .count();

        div()
            .h_flex()
            .flex_wrap()
            .gap(px(12.))
            .child(
                // 左卡：资源燃料表
                div()
                    .flex_1()
                    .min_w(px(360.))
                    .px(px(14.))
                    .py(px(11.))
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(if alert_lvl == "critical" { p.err_border } else { p.border }))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .v_flex()
                            .gap(px(4.))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(status_dot(lvl_fg))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_bold()
                                            .text_color(c(p.ink))
                                            .child("资源燃料表（Token / 费用）"),
                                    )
                                    .child(micro_badge(lvl_lbl, lvl_fg, lvl_bg, lvl_bd))
                                    .when(pct_used > 0.0, |d| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(c(lvl_fg))
                                                .child(format!("{:.0}%", pct_used.min(999.0))),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_secondary))
                                    .child(format!(
                                        "今日 {} tok · ${:.4}   |   近7日 {} tok · ${:.4}   |   {}",
                                        format_tokens_compact(today_tok),
                                        today_cost,
                                        format_tokens_compact(d7_tok),
                                        d7_cost,
                                        budget_txt
                                    )),
                            ),
                    )
                    .child(
                        Button::new("ops-open-budget-modal")
                            .xsmall()
                            .ghost()
                            .label("预算与告警")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_ops_control_modal(window, cx);
                            })),
                    ),
            )
            .child(
                // 右卡：版本槽热更新状态
                div()
                    .min_w(px(320.))
                    .px(px(14.))
                    .py(px(11.))
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(if rolled_cnt > 0 { p.err_border } else if pending_cnt > 0 { p.accent_border } else { p.border }))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .v_flex()
                            .gap(px(4.))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_bold()
                                            .text_color(c(p.ink))
                                            .child("零停机版本槽"),
                                    )
                                    .when(pending_cnt > 0, |d| {
                                        d.child(micro_badge(
                                            format!("{pending_cnt} 待切换"),
                                            p.accent,
                                            p.accent_soft,
                                            p.accent_border,
                                        ))
                                    })
                                    .when(verifying_cnt > 0, |d| {
                                        d.child(micro_badge(
                                            format!("{verifying_cnt} 金丝雀"),
                                            p.warn,
                                            p.warn_soft,
                                            p.border,
                                        ))
                                    })
                                    .when(rolled_cnt > 0, |d| {
                                        d.child(micro_badge(
                                            format!("{rolled_cnt} 已回滚"),
                                            p.err,
                                            p.err_soft,
                                            p.err_border,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_muted))
                                    .child(format!(
                                        "已建版本槽 {versioned_cnt} / {} 张卡带 · 在途轮次零中断",
                                        self.catalog_cards.len()
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap(px(6.))
                            .child(
                                Button::new("ops-hot-reload-btn")
                                    .xsmall()
                                    .ghost()
                                    .label("热刷新")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_card_hot_reload(cx);
                                    })),
                            )
                            .child(
                                Button::new("ops-releases-btn")
                                    .xsmall()
                                    .ghost()
                                    .label("版本/回滚")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_ops_control_modal(window, cx);
                                    })),
                            ),
                    ),
            )
    }

    /// 房间「设置」分页内嵌卡片：单实例资源燃料预算阈值 + 卡带版本槽热刷新/一键回滚。
    pub fn render_room_budget_and_release_card(&self, detail: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let inst = &detail["instance"];
        let card_id = inst["card_id"].as_str().unwrap_or("").to_owned();
        let u = &detail["usage_summary"];
        let today_tok = u["today_tokens"].as_u64().unwrap_or(0);
        let today_cost = u["today_cost_usd"].as_f64().unwrap_or(0.0);
        let d7_tok = u["last_7d_tokens"].as_u64().unwrap_or(0);
        let d7_cost = u["last_7d_cost_usd"].as_f64().unwrap_or(0.0);
        let alert_lvl = u["alert_level"].as_str().unwrap_or("ok");
        let (lvl_lbl, _) = alert_level_meta(alert_lvl);
        let (lvl_fg, lvl_bg, lvl_bd) = match alert_lvl {
            "critical" => (p.err, p.err_soft, p.err_border),
            "warn" => (p.warn, p.warn_soft, p.border),
            _ => (p.ok, p.ok_soft, p.ok_border),
        };

        let rel = &detail["release"];
        let cur_rev = rel["current_rev"].as_str().unwrap_or("（尚未建立版本槽）").to_owned();
        let prev_rev = rel["previous_rev"].as_str().map(str::to_owned);
        let canary_st = rel["canary_status"].as_str().unwrap_or("legacy");
        let pending_rev = rel["pending_release"]["target_rev"].as_str().map(str::to_owned);
        let rb_reason = rel["rollback_reason"].as_str().map(str::to_owned);
        let card_id_rb = card_id.clone();

        div()
            .p(px(16.))
            .rounded(px(10.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border))
            .v_flex()
            .gap(px(12.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().text_sm().font_semibold().text_color(c(p.ink)).child("资源燃料阈值与版本槽保护"))
                            .child(micro_badge(lvl_lbl, lvl_fg, lvl_bg, lvl_bd)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ink_muted))
                            .child(format!(
                                "本房今日 {} tok (${:.4}) · 近7日 {} tok (${:.4})",
                                format_tokens_compact(today_tok),
                                today_cost,
                                format_tokens_compact(d7_tok),
                                d7_cost
                            )),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .child(
                        div()
                            .w(px(170.))
                            .v_flex()
                            .gap(px(4.))
                            .child(div().text_xs().text_color(c(p.ink_secondary)).child("单日 Token 上限（0不限）"))
                            .child(Input::new(&self.room_budget_tokens_input)),
                    )
                    .child(
                        div()
                            .w(px(160.))
                            .v_flex()
                            .gap(px(4.))
                            .child(div().text_xs().text_color(c(p.ink_secondary)).child("单日费用上限 USD（0不限）"))
                            .child(Input::new(&self.room_budget_cost_input)),
                    )
                    .child(
                        div()
                            .w(px(130.))
                            .v_flex()
                            .gap(px(4.))
                            .child(div().text_xs().text_color(c(p.ink_secondary)).child("黄线预警 %（10~95）"))
                            .child(Input::new(&self.room_budget_warn_input)),
                    )
                    .child(
                        div()
                            .w(px(180.))
                            .v_flex()
                            .gap(px(4.))
                            .child(div().text_xs().text_color(c(p.ink_secondary)).child("单轮飙升熔断 Token（0关）"))
                            .child(Input::new(&self.room_budget_spike_input)),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("room-budget-pause-toggle")
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(6.))
                            .bg(c(if self.room_budget_pause_on_limit { p.ok_soft } else { p.recess }))
                            .border_1()
                            .border_color(c(if self.room_budget_pause_on_limit { p.ok_border } else { p.border }))
                            .text_xs()
                            .font_medium()
                            .text_color(c(if self.room_budget_pause_on_limit { p.ok } else { p.ink_muted }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.room_budget_pause_on_limit = !this.room_budget_pause_on_limit;
                                cx.notify();
                            }))
                            .child(if self.room_budget_pause_on_limit {
                                "✓ 达 100% 红线本轮落盘后自动软停"
                            } else {
                                "仅告警不自动软停"
                            }),
                    )
                    .child(
                        Button::new("save-room-budget-btn")
                            .small()
                            .primary()
                            .label("保存预算阈值")
                            .on_click(cx.listener(|this, _, _, cx| this.save_room_budget_settings(cx))),
                    ),
            )
            .child(
                div()
                    .pt(px(10.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(format!("当前卡带版本槽：{cur_rev}")))
                                    .child(micro_badge(
                                        canary_status_label(canary_st),
                                        if canary_st == "rolled_back" { p.err } else if canary_st == "verifying" { p.warn } else { p.ok },
                                        if canary_st == "rolled_back" { p.err_soft } else if canary_st == "verifying" { p.warn_soft } else { p.ok_soft },
                                        p.border,
                                    ))
                                    .when_some(pending_rev, |d, pr| {
                                        d.child(micro_badge(format!("待切换：{pr}"), p.accent, p.accent_soft, p.accent_border))
                                    }),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(6.))
                                    .child(
                                        Button::new("room-hot-reload-btn")
                                            .xsmall()
                                            .ghost()
                                            .label("检查热刷新")
                                            .on_click(cx.listener(|this, _, _, cx| this.trigger_card_hot_reload(cx))),
                                    )
                                    .when_some(prev_rev.clone(), |d, prev| {
                                        let cid = card_id_rb.clone();
                                        d.child(
                                            Button::new("room-rollback-btn")
                                                .xsmall()
                                                .danger()
                                                .label(format!("回滚至 {prev}"))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.trigger_card_rollback(cid.clone(), Some(prev.clone()), cx);
                                                })),
                                        )
                                    }),
                            ),
                    )
                    .when_some(rb_reason, |d, reason| {
                        d.child(div().text_xs().text_color(c(p.err)).child(format!("上次自动回滚原因：{reason}")))
                    }),
            )
    }

    /// 全局运维弹窗：资源燃料总览 + 机队预算阈值 + 全卡带版本槽与一键回滚。
    pub fn render_ops_control_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let u = &self.usage_overview;
        let today = &u["today"];
        let d24 = &u["last_24h"];
        let d7 = &u["last_7d"];
        let alert_lvl = u["fleet_alert_level"].as_str().unwrap_or("ok");
        let (lvl_lbl, _) = alert_level_meta(alert_lvl);
        let by_inst = u["by_instance"].as_array().cloned().unwrap_or_default();
        let by_prov = u["by_provider"].as_array().cloned().unwrap_or_default();

        let body = div()
            .v_flex()
            .gap(px(16.))
            .child(
                // 1. 机队资源燃料总览 + 全局预算设置
                div()
                    .p(px(14.))
                    .rounded(px(10.))
                    .bg(c(p.rail))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(div().text_sm().font_bold().text_color(c(p.ink)).child("全局资源燃料与预算熔断"))
                                    .child(micro_badge(
                                        lvl_lbl,
                                        if alert_lvl == "critical" { p.err } else if alert_lvl == "warn" { p.warn } else { p.ok },
                                        if alert_lvl == "critical" { p.err_soft } else if alert_lvl == "warn" { p.warn_soft } else { p.ok_soft },
                                        p.border,
                                    )),
                            )
                            .child(
                                div().text_xs().text_color(c(p.ink_muted)).child(format!(
                                    "今日 {} tok (${:.4}) · 24h {} tok · 近7日 {} tok (${:.4})",
                                    format_tokens_compact(today["total_tokens"].as_u64().unwrap_or(0)),
                                    today["est_cost_usd"].as_f64().unwrap_or(0.0),
                                    format_tokens_compact(d24["total_tokens"].as_u64().unwrap_or(0)),
                                    format_tokens_compact(d7["total_tokens"].as_u64().unwrap_or(0)),
                                    d7["est_cost_usd"].as_f64().unwrap_or(0.0),
                                )),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .gap(px(10.))
                            .child(
                                div()
                                    .w(px(180.))
                                    .v_flex()
                                    .gap(px(4.))
                                    .child(div().text_xs().text_color(c(p.ink_secondary)).child("全局日 Token 上限（0不限）"))
                                    .child(Input::new(&self.fleet_budget_tokens_input)),
                            )
                            .child(
                                div()
                                    .w(px(170.))
                                    .v_flex()
                                    .gap(px(4.))
                                    .child(div().text_xs().text_color(c(p.ink_secondary)).child("全局日费用上限 USD（0不限）"))
                                    .child(Input::new(&self.fleet_budget_cost_input)),
                            )
                            .child(
                                div()
                                    .w(px(130.))
                                    .v_flex()
                                    .gap(px(4.))
                                    .child(div().text_xs().text_color(c(p.ink_secondary)).child("黄线预警 %"))
                                    .child(Input::new(&self.fleet_budget_warn_input)),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .id("fleet-budget-pause-toggle")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(6.))
                                    .bg(c(if self.fleet_budget_pause_on_limit { p.ok_soft } else { p.surface }))
                                    .border_1()
                                    .border_color(c(if self.fleet_budget_pause_on_limit { p.ok_border } else { p.border }))
                                    .text_xs()
                                    .text_color(c(if self.fleet_budget_pause_on_limit { p.ok } else { p.ink_muted }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.fleet_budget_pause_on_limit = !this.fleet_budget_pause_on_limit;
                                        cx.notify();
                                    }))
                                    .child(if self.fleet_budget_pause_on_limit {
                                        "✓ 全局超红线后自动软停产线（本轮跑完再停）"
                                    } else {
                                        "全局超红线仅发告警不自动停机"
                                    }),
                            )
                            .child(
                                Button::new("save-fleet-budget-btn")
                                    .small()
                                    .primary()
                                    .label("保存全局预算")
                                    .on_click(cx.listener(|this, _, _, cx| this.save_fleet_budget_settings(cx))),
                            ),
                    )
                    .when(!by_prov.is_empty(), |d| {
                        d.child(
                            div().h_flex().flex_wrap().gap(px(6.)).children(
                                by_prov.iter().take(6).map(|pr| {
                                    let nm = pr["name"].as_str().unwrap_or("-");
                                    let t = pr["today_tokens"].as_u64().unwrap_or(0);
                                    let c_usd = pr["today_cost_usd"].as_f64().unwrap_or(0.0);
                                    micro_badge(
                                        format!("{nm}: {} tok / ${:.4}", format_tokens_compact(t), c_usd),
                                        p.ink_secondary,
                                        p.surface,
                                        p.border,
                                    )
                                }),
                            ),
                        )
                    })
                    .when(!by_inst.is_empty(), |d| {
                        d.child(
                            div().v_flex().gap(px(4.)).children(by_inst.iter().take(8).map(|row| {
                                let nm = row["instance_name"].as_str().unwrap_or("-");
                                let cid = row["card_id"].as_str().unwrap_or("-");
                                let t_tok = row["today_tokens"].as_u64().unwrap_or(0);
                                let t_usd = row["today_cost_usd"].as_f64().unwrap_or(0.0);
                                let pct = row["pct_used"].as_f64().unwrap_or(0.0);
                                let lvl = row["alert_level"].as_str().unwrap_or("ok");
                                div()
                                    .px(px(8.))
                                    .py(px(5.))
                                    .rounded(px(6.))
                                    .bg(c(p.surface))
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .text_xs()
                                    .child(div().font_medium().text_color(c(p.ink)).child(format!("{nm} ({cid})")))
                                    .child(div().text_color(c(p.ink_secondary)).child(format!(
                                        "今日 {} tok · ${:.4} · {:.0}% ({})",
                                        format_tokens_compact(t_tok),
                                        t_usd,
                                        pct,
                                        alert_level_meta(lvl).0
                                    )))
                            })),
                        )
                    }),
            )
            .child(
                // 2. 卡带版本槽零停机热更新与回滚管理
                div()
                    .p(px(14.))
                    .rounded(px(10.))
                    .bg(c(p.rail))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_sm().font_bold().text_color(c(p.ink)).child("生产卡带版本槽与零停机热更新"))
                            .child(
                                Button::new("modal-hot-reload-all")
                                    .xsmall()
                                    .primary()
                                    .label("立即检查并热刷新")
                                    .on_click(cx.listener(|this, _, _, cx| this.trigger_card_hot_reload(cx))),
                            ),
                    )
                    .child(div().v_flex().gap(px(6.)).children(
                        self.card_releases.iter().enumerate().map(|(i, rel)| {
                            let cid = rel["card_id"].as_str().unwrap_or("-").to_owned();
                            let title = rel["title"].as_str().unwrap_or(&cid).to_owned();
                            let cur = rel["current_rev"].as_str().unwrap_or("未建版本槽").to_owned();
                            let prev = rel["previous_rev"].as_str().map(str::to_owned);
                            let canary = rel["canary_status"].as_str().unwrap_or("legacy");
                            let pend = rel["pending_release"]["target_rev"].as_str().map(str::to_owned);
                            let cid_rb = cid.clone();
                            div()
                                .p(px(10.))
                                .rounded(px(8.))
                                .bg(c(p.surface))
                                .border_1()
                                .border_color(c(p.border))
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .v_flex()
                                        .gap(px(3.))
                                        .child(
                                            div()
                                                .h_flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(title))
                                                .child(micro_badge(
                                                    canary_status_label(canary),
                                                    if canary == "rolled_back" { p.err } else if canary == "verifying" { p.warn } else { p.ok },
                                                    if canary == "rolled_back" { p.err_soft } else if canary == "verifying" { p.warn_soft } else { p.ok_soft },
                                                    p.border,
                                                ))
                                                .when_some(pend, |d, pr| {
                                                    d.child(micro_badge(format!("待切 {pr}"), p.accent, p.accent_soft, p.accent_border))
                                                }),
                                        )
                                        .child(div().text_xs().text_color(c(p.ink_muted)).child(format!(
                                            "{cid} · 当前：{cur}{}",
                                            prev.as_deref().map(|v| format!(" · 上版：{v}")).unwrap_or_default()
                                        ))),
                                )
                                .when_some(prev, |d, pr| {
                                    d.child(
                                        Button::new(SharedString::from(format!("modal-rb-{i}")))
                                            .xsmall()
                                            .danger()
                                            .label("一键回滚")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_card_rollback(cid_rb.clone(), Some(pr.clone()), cx);
                                            })),
                                    )
                                })
                        }),
                    )),
            );

        div()
            .w(px(760.))
            .max_h(px(640.))
            .rounded(px(14.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border_strong))
            .v_flex()
            .child(
                div()
                    .px(px(18.))
                    .py(px(14.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(icon_label("settings", 15.0, p.accent, "24h 运维中心 · 资源燃料与零停机版本槽", 7.0))
                    .child(
                        Button::new("ops-modal-close")
                            .xsmall()
                            .ghost()
                            .label("关闭")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = RuntimeModal::None;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().p(px(16.)).child(body).overflow_y_scrollbar())
    }
}
