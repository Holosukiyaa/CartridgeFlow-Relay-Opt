//! 24h 工业运行运维面板：资源燃料表（Token/费用消耗与三档阈值告警熔断）+ 版本槽零停机热更新与一键回滚。

use crate::bridge::{RuntimeBridge, check_ok_payload};
use crate::runtime_app::RuntimeDeskApp;
use crate::runtime_app::state::*;
use crate::theme::c;
use crate::ui_kit::{btn_mono, btn_outline, dot, toggle_pill};
use crate::widgets::{lucide_icon, status_dot};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, StyledExt};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, InteractiveElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px, relative,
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

    /// 首页条件式单行运维提示条：健康静默期完全隐藏（0px），仅在预算告警 / 待热切换 / 金丝雀验证 / 自动回滚时浮出。
    pub fn render_ops_alert_banner_if_needed(&self, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.p();
        let u = &self.usage_overview;
        let today_tok = u["today"]["total_tokens"].as_u64().unwrap_or(0);
        let today_cost = u["today"]["est_cost_usd"].as_f64().unwrap_or(0.0);
        let pct_used = u["fleet_pct_used"].as_f64().unwrap_or(0.0);
        let alert_lvl = u["fleet_alert_level"].as_str().unwrap_or("ok");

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

        let has_budget_alert = alert_lvl == "critical" || alert_lvl == "warn";
        let has_release_event = pending_cnt > 0 || verifying_cnt > 0 || rolled_cnt > 0;
        if !has_budget_alert && !has_release_event {
            return None;
        }

        let is_err = alert_lvl == "critical" || rolled_cnt > 0;
        let (bg, bd, fg) = if is_err {
            (p.err_soft, p.err_border, p.err)
        } else if alert_lvl == "warn" || verifying_cnt > 0 {
            (p.warn_soft, p.warn_border, p.warn)
        } else {
            (p.accent_soft, p.accent_border, p.accent)
        };

        let mut parts: Vec<String> = Vec::new();
        if alert_lvl == "critical" {
            parts.push(format!(
                "燃料红线熔断（今日 {} tok · ${:.4}，{:.0}%）",
                format_tokens_compact(today_tok),
                today_cost,
                pct_used.min(999.0)
            ));
        } else if alert_lvl == "warn" {
            parts.push(format!(
                "燃料接近上限（今日 {} tok · ${:.4}，{:.0}%）",
                format_tokens_compact(today_tok),
                today_cost,
                pct_used.min(999.0)
            ));
        }
        if rolled_cnt > 0 {
            parts.push(format!("{rolled_cnt} 张卡带金丝雀失败已自动回滚"));
        }
        if pending_cnt > 0 {
            parts.push(format!("{pending_cnt} 张卡带待热切换"));
        }
        if verifying_cnt > 0 {
            parts.push(format!("{verifying_cnt} 张卡带金丝雀验证中"));
        }

        Some(
            div()
                .px(px(14.))
                .py(px(9.))
                .rounded(px(10.))
                .bg(c(bg))
                .border_1()
                .border_color(c(bd))
                .h_flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap(px(8.))
                        .min_w_0()
                        .child(status_dot(fg))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_medium()
                                .text_color(c(fg))
                                .child(parts.join("  ·  ")),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .h_flex()
                        .items_center()
                        .gap(px(6.))
                        .when(pending_cnt > 0, |d| {
                            d.child(
                                Button::new("ops-hot-reload-btn")
                                    .xsmall()
                                    .primary()
                                    .label("立即热切换")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_card_hot_reload(cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new("ops-open-budget-modal")
                                .xsmall()
                                .ghost()
                                .label("运维中心")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_ops_control_modal(window, cx);
                                })),
                        ),
                ),
        )
    }

    /// 1:1 渲染 `ConfigTab.tsx` 高级折叠内嵌区（每日 token/费用上限 + 进度条 + 红线熔断开关 + 版本槽）。
    pub fn render_room_budget_and_release_card(&self, detail: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let inst = &detail["instance"];
        let card_id = inst["card_id"].as_str().unwrap_or("").to_owned();
        let u = &detail["usage_summary"];
        let today_tok = u["today_tokens"].as_u64().unwrap_or(0);
        let today_cost = u["today_cost_usd"].as_f64().unwrap_or(0.0);
        let rel = &detail["release"];
        let cur_rev = rel["current_rev"].as_str().unwrap_or("r01").to_owned();
        let prev_rev = rel["previous_rev"].as_str().map(str::to_owned);
        let canary_st = rel["canary_status"].as_str().unwrap_or("legacy");
        let card_id_rb = card_id.clone();

        // 零手输：点击单房燃料档位胶囊即刻生效
        let cur_cost_lim = self
            .room_budget_cost_input
            .read(cx)
            .value()
            .trim()
            .parse::<f64>()
            .unwrap_or(0.0);
        let cur_warn_pct = self
            .room_budget_warn_input
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .unwrap_or(80);
        let used_frac = if cur_cost_lim > 0.0 {
            ((today_cost / cur_cost_lim) as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };

        div()
            .v_flex()
            // 燃料油表与一键档位（彻底清除手填数字框）
            .child(
                div()
                    .px(px(20.))
                    .py(px(16.))
                    .border_b_1()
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
                                    .v_flex()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_medium()
                                            .text_color(c(p.ink))
                                            .child("单房燃料油表与日预算上限"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(c(p.ink_muted))
                                            .child(format!(
                                                "今日已用 {} tok · ${:.3}  /  上限 {}",
                                                format_tokens_compact(today_tok),
                                                today_cost,
                                                if cur_cost_lim > 0.0 {
                                                    format!("${cur_cost_lim:.2}")
                                                } else {
                                                    "不限".into()
                                                }
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .id("room-budget-ask-ai")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_steward_with_prompt(
                                            "帮我调整本房间的每日 Token/费用预算上限与黄线预警阈值：".into(),
                                            window,
                                            cx,
                                        );
                                    }))
                                    .child(
                                        btn_outline(Some("sparkles"), "让管家精调", p)
                                            .h(px(26.))
                                            .text_size(px(11.5)),
                                    ),
                            ),
                    )
                    .when(cur_cost_lim > 0.0, |d| {
                        d.child(
                            div()
                                .h(px(4.))
                                .w_full()
                                .rounded_full()
                                .bg(c(p.track))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(used_frac))
                                        .rounded_full()
                                        .bg(c(if used_frac * 100.0 >= cur_warn_pct as f32 {
                                            p.warn
                                        } else {
                                            p.accent
                                        })),
                                ),
                        )
                    })
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child("日预算"))
                            .children(
                                [
                                    (0.0_f64, "不限"),
                                    (0.5, "$0.50"),
                                    (2.0, "$2.00"),
                                    (5.0, "$5.00"),
                                    (20.0, "$20.00"),
                                ]
                                .into_iter()
                                .enumerate()
                                .map(|(bi, (val, lbl))| {
                                    let sel = (cur_cost_lim - val).abs() < 0.01;
                                    div()
                                        .id(SharedString::from(format!("rb-cost-{bi}")))
                                        .cursor_pointer()
                                        .px(px(9.))
                                        .py(px(3.))
                                        .rounded(px(5.))
                                        .bg(c(if sel { p.accent_soft } else { p.recess }))
                                        .border_1()
                                        .border_color(c(if sel { p.accent_border } else { p.border }))
                                        .text_size(px(11.5))
                                        .text_color(c(if sel { p.accent } else { p.ink_secondary }))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            let s = if val <= 0.0 {
                                                "0".to_owned()
                                            } else {
                                                format!("{val:.2}")
                                            };
                                            this.room_budget_cost_input
                                                .update(cx, |inp, cx| inp.set_value(s, window, cx));
                                            this.save_room_budget_settings(cx);
                                        }))
                                        .child(lbl)
                                }),
                            )
                            .child(div().mx(px(4.)).w(px(1.)).h(px(14.)).bg(c(p.border)))
                            .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child("黄线预警"))
                            .children([70u32, 80, 90].into_iter().map(|pct| {
                                let sel = cur_warn_pct == pct;
                                div()
                                    .id(SharedString::from(format!("rb-warn-{pct}")))
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(5.))
                                    .bg(c(if sel { p.surface_soft } else { p.recess }))
                                    .border_1()
                                    .border_color(c(if sel { p.ink } else { p.border }))
                                    .text_size(px(11.5))
                                    .text_color(c(if sel { p.ink } else { p.ink_secondary }))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.room_budget_warn_input.update(cx, |inp, cx| {
                                            inp.set_value(pct.to_string(), window, cx)
                                        });
                                        this.save_room_budget_settings(cx);
                                    }))
                                    .child(format!("{pct}%"))
                            })),
                    ),
            )
            // 红线软熔断开关（切换即自动保存）
            .child(
                div()
                    .px(px(20.))
                    .py(px(14.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .v_flex()
                            .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child("红线熔断"))
                            .child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child("达到上限后，当前轮结束后自动暂停本房")),
                    )
                    .child(
                        div()
                            .id("room-budget-pause-toggle")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.room_budget_pause_on_limit = !this.room_budget_pause_on_limit;
                                this.save_room_budget_settings(cx);
                            }))
                            .child(toggle_pill(self.room_budget_pause_on_limit, p)),
                    ),
            )
            // 版本槽
            .child(
                div()
                    .px(px(20.))
                    .py(px(14.))
                    .v_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .v_flex()
                                    .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child("版本槽"))
                                    .child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child(format!("{card_id} · 切换时不中断值班"))),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .id("room-hot-reload-btn")
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.trigger_card_hot_reload(cx);
                                            }))
                                            .child(btn_outline(None, "检查热刷新", p).h(px(26.)).text_size(px(11.5))),
                                    )
                                    .when_some(prev_rev.clone(), |d, prev| {
                                        let cid = card_id_rb.clone();
                                        d.child(
                                            div()
                                                .id("room-rollback-btn")
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.trigger_card_rollback(cid.clone(), Some(prev.clone()), cx);
                                                }))
                                                .child(btn_outline(Some("rotate-ccw"), "一键回滚", p).h(px(26.)).text_size(px(11.5))),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .border_t_1()
                            .border_color(c(p.border))
                            .pt(px(8.))
                            .h_flex()
                            .items_center()
                            .gap(px(10.))
                            .text_size(px(12.))
                            .child(dot(if canary_st == "rolled_back" { p.err } else { p.ok }))
                            .child(div().font_medium().text_color(c(p.ink)).child(cur_rev))
                            .child(div().flex_1().text_color(c(p.ink_muted)).child(canary_status_label(canary_st)))
                            .when_some(prev_rev, |d, pr| {
                                d.child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child(format!("上版 {pr}")))
                            }),
                    ),
            )
    }

    /// 1:1 渲染 `运行台.zip/src/components/Modals.tsx` `OpsModal`（燃料账本 3 大数 + 分房占比条 + 预算限制 + 零停机版本槽）。
    pub fn render_ops_control_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let u = &self.usage_overview;
        let today = &u["today"];
        let d24 = &u["last_24h"];
        let d7 = &u["last_7d"];
        let today_cost = today["est_cost_usd"].as_f64().unwrap_or(0.0);
        let d24_cost = d24["est_cost_usd"].as_f64().unwrap_or(0.0);
        let d7_cost = d7["est_cost_usd"].as_f64().unwrap_or(0.0);
        let today_tok = today["total_tokens"].as_u64().unwrap_or(0);
        let d24_tok = d24["total_tokens"].as_u64().unwrap_or(0);
        let d7_tok = d7["total_tokens"].as_u64().unwrap_or(0);
        let by_inst = u["by_instance"].as_array().cloned().unwrap_or_default();
        let max_inst_cost = by_inst
            .iter()
            .map(|r| r["today_cost_usd"].as_f64().unwrap_or(0.0))
            .fold(0.01_f64, f64::max);

        let stat_col = |label: &'static str, val: String, sub: String| {
            div()
                .flex_1()
                .v_flex()
                .child(div().text_size(px(11.)).font_medium().text_color(c(p.ink_muted)).child(label))
                .child(div().mt(px(6.)).text_size(px(22.)).font_bold().text_color(c(p.ink)).child(val))
                .child(div().mt(px(6.)).text_size(px(11.)).text_color(c(p.ink_muted)).child(sub))
        };

        let body = div()
            .v_flex()
            .gap(px(18.))
            // 1. 燃料账本
            .child(
                div()
                    .v_flex()
                    .gap(px(10.))
                    .child(div().text_size(px(13.)).font_semibold().text_color(c(p.ink)).child("燃料账本"))
                    .child(
                        div()
                            .rounded(px(12.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .px(px(22.))
                            .py(px(18.))
                            .v_flex()
                            .gap(px(16.))
                            .child(
                                div()
                                    .h_flex()
                                    .child(stat_col("今日", format!("${today_cost:.2}"), format!("{} tok", format_tokens_compact(today_tok))))
                                    .child(stat_col("近 24 小时", format!("${d24_cost:.2}"), format!("{} tok", format_tokens_compact(d24_tok))))
                                    .child(stat_col("近 7 日", format!("${d7_cost:.2}"), format!("{} tok", format_tokens_compact(d7_tok)))),
                            )
                            .when(!by_inst.is_empty(), |d| {
                                d.child(div().h(px(1.)).bg(c(p.border))).child(
                                    div().v_flex().gap(px(10.)).children(by_inst.iter().take(6).map(|row| {
                                        let nm = row["instance_name"].as_str().unwrap_or("-").to_owned();
                                        let cost = row["today_cost_usd"].as_f64().unwrap_or(0.0);
                                        let frac = (cost / max_inst_cost).clamp(0.02, 1.0) as f32;
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap(px(14.))
                                            .text_size(px(12.5))
                                            .child(div().w(px(130.)).truncate().text_color(c(p.ink_secondary)).child(nm))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .h(px(2.5))
                                                    .rounded_full()
                                                    .bg(c(p.track))
                                                    .child(div().h_full().w(relative(frac)).rounded_full().bg(c(p.accent))),
                                            )
                                            .child(div().w(px(52.)).flex().justify_end().text_color(c(p.ink_muted)).child(format!("${cost:.2}")))
                                    })),
                                )
                            }),
                    )
                    // 零手输：全局预算档位胶囊 + 让总控 AI 调整
                    .child({
                        let cur_f_cost = self
                            .fleet_budget_cost_input
                            .read(cx)
                            .value()
                            .trim()
                            .parse::<f64>()
                            .unwrap_or(0.0);
                        let cur_f_warn = self
                            .fleet_budget_warn_input
                            .read(cx)
                            .value()
                            .trim()
                            .parse::<u32>()
                            .unwrap_or(80);
                        div()
                            .rounded(px(10.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .px(px(18.))
                            .py(px(14.))
                            .v_flex()
                            .gap(px(10.))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_medium()
                                            .text_color(c(p.ink))
                                            .child(format!(
                                                "全局日费用上限：{}  ·  黄线预警：{}%",
                                                if cur_f_cost > 0.0 {
                                                    format!("${cur_f_cost:.2}")
                                                } else {
                                                    "不限".into()
                                                },
                                                cur_f_warn
                                            )),
                                    )
                                    .child(
                                        div()
                                            .id("fleet-budget-ask-ai")
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.open_fleet_with_prompt(
                                                    "帮我按当前 24h 产线消耗设置全局每日 Token 与费用预算告警阈值：".into(),
                                                    window,
                                                    cx,
                                                );
                                            }))
                                            .child(
                                                btn_outline(Some("sparkles"), "让总控 AI 精调", p)
                                                    .h(px(26.))
                                                    .text_size(px(11.5)),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child("日上限"))
                                    .children(
                                        [
                                            (0.0_f64, "不限"),
                                            (2.0, "$2"),
                                            (5.0, "$5"),
                                            (20.0, "$20"),
                                            (50.0, "$50"),
                                        ]
                                        .into_iter()
                                        .enumerate()
                                        .map(|(fi, (val, lbl))| {
                                            let sel = (cur_f_cost - val).abs() < 0.01;
                                            div()
                                                .id(SharedString::from(format!("fb-cost-{fi}")))
                                                .cursor_pointer()
                                                .px(px(9.))
                                                .py(px(3.))
                                                .rounded(px(5.))
                                                .bg(c(if sel { p.accent_soft } else { p.recess }))
                                                .border_1()
                                                .border_color(c(if sel { p.accent_border } else { p.border }))
                                                .text_size(px(11.5))
                                                .text_color(c(if sel { p.accent } else { p.ink_secondary }))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    let s = if val <= 0.0 {
                                                        "0".to_owned()
                                                    } else {
                                                        format!("{val:.2}")
                                                    };
                                                    this.fleet_budget_cost_input
                                                        .update(cx, |inp, cx| inp.set_value(s, window, cx));
                                                    this.save_fleet_budget_settings(cx);
                                                }))
                                                .child(lbl)
                                        }),
                                    )
                                    .child(div().mx(px(4.)).w(px(1.)).h(px(14.)).bg(c(p.border)))
                                    .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child("预警"))
                                    .children([70u32, 80, 90].into_iter().map(|pct| {
                                        let sel = cur_f_warn == pct;
                                        div()
                                            .id(SharedString::from(format!("fb-warn-{pct}")))
                                            .cursor_pointer()
                                            .px(px(8.))
                                            .py(px(3.))
                                            .rounded(px(5.))
                                            .bg(c(if sel { p.surface_soft } else { p.recess }))
                                            .border_1()
                                            .border_color(c(if sel { p.ink } else { p.border }))
                                            .text_size(px(11.5))
                                            .text_color(c(if sel { p.ink } else { p.ink_secondary }))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.fleet_budget_warn_input.update(cx, |inp, cx| {
                                                    inp.set_value(pct.to_string(), window, cx)
                                                });
                                                this.save_fleet_budget_settings(cx);
                                            }))
                                            .child(format!("{pct}%"))
                                    })),
                            )
                    })
                    // 超额软暂停开关行
                    .child(
                        div()
                            .rounded(px(10.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .px(px(18.))
                            .py(px(12.))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .v_flex()
                                    .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child("超额软暂停"))
                                    .child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child("达到上限后，等当前轮次完成再暂停，不打断执行中的任务。")),
                            )
                            .child(
                                div()
                                    .id("fleet-budget-pause-toggle")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.fleet_budget_pause_on_limit = !this.fleet_budget_pause_on_limit;
                                        this.save_fleet_budget_settings(cx);
                                    }))
                                    .child(toggle_pill(self.fleet_budget_pause_on_limit, p)),
                            ),
                    ),
            )
            // 2. 零停机版本槽
            .child(
                div()
                    .v_flex()
                    .gap(px(10.))
                    .child(div().text_size(px(13.)).font_semibold().text_color(c(p.ink)).child("零停机版本槽"))
                    .child(
                        div()
                            .rounded(px(12.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .overflow_hidden()
                            .v_flex()
                            .children(self.card_releases.iter().enumerate().map(|(i, rel)| {
                                let cid = rel["card_id"].as_str().unwrap_or("-").to_owned();
                                let cur = rel["current_rev"].as_str().unwrap_or("r01").to_owned();
                                let prev = rel["previous_rev"].as_str().map(str::to_owned);
                                let canary = rel["canary_status"].as_str().unwrap_or("legacy");
                                let cid_rb = cid.clone();
                                div()
                                    .h(px(56.))
                                    .px(px(18.))
                                    .when(i > 0, |d| d.border_t_1().border_color(c(p.border)))
                                    .h_flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(dot(if canary == "rolled_back" { p.err } else { p.ok }))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .v_flex()
                                            .child(div().truncate().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child(cid))
                                            .child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child(format!(
                                                "{cur} · {}{}",
                                                canary_status_label(canary),
                                                prev.as_deref().map(|v| format!(" · 上一版 {v}")).unwrap_or_default()
                                            ))),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("ops-hr-{i}")))
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.trigger_card_hot_reload(cx);
                                            }))
                                            .child(btn_outline(None, "检查热刷新", p).h(px(28.)).text_size(px(11.5))),
                                    )
                                    .when_some(prev, |d, pr| {
                                        d.child(
                                            div()
                                                .id(SharedString::from(format!("modal-rb-{i}")))
                                                .cursor_pointer()
                                                .h(px(28.))
                                                .px(px(10.))
                                                .rounded(px(6.))
                                                .h_flex()
                                                .items_center()
                                                .gap(px(4.))
                                                .text_size(px(11.5))
                                                .text_color(c(p.ink_secondary))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.trigger_card_rollback(cid_rb.clone(), Some(pr.clone()), cx);
                                                }))
                                                .child(lucide_icon("rotate-ccw", 12.0, p.ink_muted))
                                                .child("一键回滚"),
                                        )
                                    })
                            })),
                    ),
            );

        div()
            .w(px(680.))
            .h(px(700.))
            .max_h(px(740.))
            .rounded(px(14.))
            .bg(c(p.rail))
            .border_1()
            .border_color(c(p.border_strong))
            .overflow_hidden()
            .v_flex()
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(22.))
                    .py(px(18.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_start()
                    .justify_between()
                    .child(
                        div()
                            .v_flex()
                            .child(div().text_size(px(15.)).font_semibold().text_color(c(p.ink)).child("24h 运维中心"))
                            .child(div().mt(px(3.)).text_size(px(12.)).text_color(c(p.ink_muted)).child("全局燃料账本与零停机版本槽")),
                    )
                    .child(
                        div()
                            .id("ops-modal-close")
                            .cursor_pointer()
                            .w(px(26.))
                            .h(px(26.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(15.))
                            .text_color(c(p.ink_muted))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = RuntimeModal::None;
                                cx.notify();
                            }))
                            .child("×"),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(div().size_full().p(px(22.)).child(body).overflow_y_scrollbar()),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(22.))
                    .py(px(14.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .bg(c(p.surface))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(p.ink_muted))
                            .child("所有阈值与开关点选后立即生效"),
                    )
                    .child(
                        div()
                            .id("ops-done-btn")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = RuntimeModal::None;
                                cx.notify();
                            }))
                            .child(btn_mono(None, "完成", p).h(px(30.))),
                    ),
            )
    }
}
