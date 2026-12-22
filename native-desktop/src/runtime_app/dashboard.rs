//! 页面 1：1:1 还原 GitHub origin/main desktop/ui/runtime.html + common.css 运行台首页（完整供应链余粮、倒计时/定量、下游联动、提案告警、双图成品直达与全功能总控 AI）。

use crate::runtime_app::RuntimeDeskApp;
use crate::runtime_app::ops_panel::{alert_level_meta, format_tokens_compact};
use crate::runtime_app::state::*;
use crate::theme::c;
use crate::ui_kit::{
    btn_mono, btn_outline, kpi_block, lav_pill, mini_activity_strip, progress_segment, section_head,
};
use crate::widgets::{
    lucide_icon, selectable_markdown, status_dot, unwrap_steward_message,
};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::StyledExt;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, ObjectFit, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, StyledImage as _, Window, div, img, px,
};
use serde_json::Value;

/// 从 `outputs_summary` / `last_outputs` 数组中提取可展示的图片路径、视频标记与标题/副标题。
fn extract_deliverable_info(
    outputs: &[Value],
    fallback_title: &str,
) -> (Vec<String>, bool, String, String) {
    let mut imgs = Vec::new();
    let mut has_video = false;
    let mut headline = String::new();
    let mut specs: Vec<String> = Vec::new();

    for item in outputs {
        let lbl = item["label"].as_str().unwrap_or("");
        let val = item["value"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| {
                if item["value"].is_number() || item["value"].is_boolean() {
                    Some(item["value"].to_string())
                } else {
                    None
                }
            })
            .unwrap_or_default();
        let trimmed = val.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if (lower.ends_with(".mp4") || lower.ends_with(".webm") || lower.ends_with(".mov"))
            && std::path::Path::new(trimmed).is_file()
        {
            has_video = true;
            continue;
        }
        if (lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".webp"))
            && std::path::Path::new(trimmed).is_file()
        {
            if imgs.len() < 2 && !imgs.iter().any(|p| p == trimmed) {
                imgs.push(trimmed.to_owned());
            }
            continue;
        }
        if lower.ends_with(".md")
            || lower.ends_with(".json")
            || lower.ends_with(".srt")
            || lower.ends_with(".mp4")
            || lower.ends_with(".db")
            || trimmed.starts_with("C:\\")
            || trimmed.starts_with('/')
        {
            continue;
        }
        if headline.is_empty()
            && (lbl.contains("标题")
                || lbl.contains("作品")
                || lbl.contains("主题")
                || lbl.contains("摘要")
                || trimmed.chars().count() >= 8)
        {
            headline = trimmed.to_owned();
        } else if specs.len() < 3 && trimmed.chars().count() <= 48 {
            if !lbl.is_empty() {
                specs.push(format!("{lbl}：{trimmed}"));
            } else {
                specs.push(trimmed.to_owned());
            }
        }
    }

    if headline.is_empty() {
        headline = fallback_title.to_owned();
    }
    (imgs, has_video, headline, specs.join("  ·  "))
}

impl RuntimeDeskApp {
    /// 1:1 对齐 Figma Make `Rail.tsx`：216px（可折叠至 56px）左侧导航栏。
    pub fn render_runtime_sidebar(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let collapsed = self.sidebar_collapsed;
        let in_room = self.page == RuntimePage::Room;
        let on_overview = self.page == RuntimePage::Dashboard;

        let briefing_cnt = self
            .instances
            .iter()
            .filter(|i| i["has_active_briefing"].as_bool() == Some(true))
            .count();
        let pending_fleet_proposals = self.fleet_overview["fleet_state"]["pending_proposals"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|pr| pr["status"].as_str() == Some("pending"))
                    .count()
            })
            .unwrap_or_else(|| {
                self.fleet_overview["summary"]["pending_proposals"]
                    .as_u64()
                    .unwrap_or(0) as usize
            });
        let ai_alert = if in_room {
            self.current_detail
                .as_ref()
                .map(|d| {
                    let st = &d["steward_state"];
                    let pp = st["pending_proposals"]
                        .as_array()
                        .map(|a| a.iter().filter(|pr| pr["status"].as_str() == Some("pending")).count())
                        .unwrap_or(0);
                    let hb = d["latest_briefing"]
                        .as_object()
                        .or_else(|| st["latest_briefing"].as_object())
                        .is_some_and(|b| b.get("acknowledged").and_then(Value::as_bool) != Some(true));
                    pp > 0 || hb
                })
                .unwrap_or(false)
        } else {
            pending_fleet_proposals + briefing_cnt > 0
        };
        let ai_open = if in_room {
            self.prefs.runtime_steward_open
        } else {
            self.prefs.runtime_fleet_open
        };

        let env_ok = self
            .env_health
            .as_ref()
            .and_then(|v| v["all_core_ready"].as_bool())
            .unwrap_or(true);
        let u = &self.usage_overview;
        let today_cost = u["today"]["est_cost_usd"].as_f64().unwrap_or(0.0);
        let alert_lvl = u["fleet_alert_level"].as_str().unwrap_or("ok");
        let pending_rel = self
            .card_releases
            .iter()
            .filter(|r| r.get("pending_release").is_some_and(|v| v.is_object()))
            .count();
        let rolled_rel = self
            .card_releases
            .iter()
            .filter(|r| r["canary_status"].as_str() == Some("rolled_back"))
            .count();
        let ops_dot = if alert_lvl == "critical" || rolled_rel > 0 {
            p.err
        } else if alert_lvl == "warn" || pending_rel > 0 {
            p.warn
        } else {
            p.ok
        };

        let logo_mark = div()
            .w(px(20.))
            .h(px(20.))
            .flex_shrink_0()
            .rounded(px(5.))
            .bg(c(p.ink))
            .flex()
            .items_center()
            .justify_center()
            .child(lucide_icon("play", 9.5, p.rail));

        let header = if collapsed {
            div()
                .py(px(12.))
                .v_flex()
                .items_center()
                .gap(px(8.))
                .child(logo_mark)
                .child(
                    div()
                        .id("rt-sb-expand")
                        .cursor_pointer()
                        .w(px(28.))
                        .h(px(28.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sidebar_collapsed = false;
                            cx.notify();
                        }))
                        .child(lucide_icon("panel-left-open", 15.0, p.ink_muted)),
                )
        } else {
            div()
                .h(px(48.))
                .pl(px(16.))
                .pr(px(8.))
                .h_flex()
                .items_center()
                .gap(px(8.))
                .child(logo_mark)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .v_flex()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_semibold()
                                .text_color(c(p.ink))
                                .child("CartridgeFlow"),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(c(p.ink_muted))
                                .child("运行台"),
                        ),
                )
                .child(
                    div()
                        .id("rt-theme-quick")
                        .cursor_pointer()
                        .w(px(28.))
                        .h(px(28.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _, _, cx| {
                            let next = this.theme.toggled();
                            this.switch_theme(next, cx);
                        }))
                        .child(lucide_icon(
                            if self.theme.is_dark() { "sun" } else { "moon" },
                            14.5,
                            p.ink_muted,
                        )),
                )
                .child(
                    div()
                        .id("rt-sb-collapse")
                        .cursor_pointer()
                        .w(px(28.))
                        .h(px(28.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sidebar_collapsed = true;
                            cx.notify();
                        }))
                        .child(lucide_icon("panel-left-close", 14.5, p.ink_muted)),
                )
        };

        let nav_scroll = div()
            .flex_1()
            .min_h_0()
            .pt(px(8.))
            .px(px(if collapsed { 8. } else { 12. }))
            .v_flex()
            .gap(px(2.))
            .child(
                div()
                    .id("nav-rt-overview")
                    .cursor_pointer()
                    .relative()
                    .h(px(36.))
                    .px(px(if collapsed { 0. } else { 10. }))
                    .rounded(px(6.))
                    .bg(c(if on_overview { p.surface } else { p.rail }))
                    .h_flex()
                    .items_center()
                    .when(collapsed, |d| d.justify_center())
                    .gap(px(10.))
                    .text_size(px(13.))
                    .font_medium()
                    .text_color(c(if on_overview { p.ink } else { p.ink_secondary }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.page = RuntimePage::Dashboard;
                        this.instance_switcher_open = false;
                        this.room_preset_popover_open = false;
                        this.refresh_dashboard(cx);
                    }))
                    .when(on_overview && !collapsed, |d| {
                        d.child(div().absolute().left(px(0.)).top(px(10.)).child(lav_pill(16.0, p.lav)))
                    })
                    .child(lucide_icon(
                        "layout-dashboard",
                        15.0,
                        if on_overview { p.ink } else { p.ink_secondary },
                    ))
                    .when(!collapsed, |d| d.child("运行总览")),
            )
            .child(
                div()
                    .mt(px(22.))
                    .mb(px(4.))
                    .h(px(24.))
                    .px(px(if collapsed { 0. } else { 10. }))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .when(collapsed, |d| d.justify_center())
                    .when(!collapsed, |d| {
                        d.child(
                            div()
                                .text_size(px(11.))
                                .font_medium()
                                .text_color(c(p.ink_muted))
                                .child("产线房间"),
                        )
                    })
                    .child(
                        div()
                            .id("sb-create-quick")
                            .cursor_pointer()
                            .w(px(22.))
                            .h(px(22.))
                            .rounded(px(5.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.active_modal = RuntimeModal::CreateInstance;
                                this.rebuild_create_dynamic_inputs(window, cx);
                                cx.notify();
                            }))
                            .child(lucide_icon("plus", 13.5, p.ink_muted)),
                    ),
            )
            .children(self.instances.iter().enumerate().map(|(idx, inst)| {
                let id = inst["id"].as_str().unwrap_or("").to_owned();
                let name = inst["name"].as_str().unwrap_or("未命名房间").to_owned();
                let status = inst["status"].as_str().unwrap_or("paused");
                let is_sel = in_room && self.selected_instance_id.as_deref() == Some(id.as_str());
                let is_running = self.live_running_instance.as_deref() == Some(id.as_str());
                let dot_col = if is_running {
                    p.lav
                } else if status == "active" {
                    p.ok
                } else if status == "needs_attention" {
                    p.warn
                } else {
                    p.ink_muted
                };
                let id_click = id.clone();

                div()
                    .id(SharedString::from(format!("sb-room-{idx}")))
                    .cursor_pointer()
                    .relative()
                    .h(px(36.))
                    .overflow_hidden()
                    .px(px(if collapsed { 0. } else { 10. }))
                    .rounded(px(6.))
                    .bg(c(if is_sel { p.surface } else { p.rail }))
                    .h_flex()
                    .items_center()
                    .when(collapsed, |d| d.justify_center())
                    .gap(px(10.))
                    .text_size(px(13.))
                    .font_medium()
                    .text_color(c(if is_sel { p.ink } else { p.ink_secondary }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_instance_room(id_click.clone(), window, cx);
                    }))
                    .when(is_sel && !collapsed, |d| {
                        d.child(div().absolute().left(px(0.)).top(px(10.)).child(lav_pill(16.0, p.lav)))
                    })
                    .child(
                        div()
                            .w(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(status_dot(dot_col)),
                    )
                    .when(!collapsed, |d| {
                        d.child(div().min_w_0().flex_1().truncate().child(name))
                    })
            }))
            .overflow_y_scrollbar();

        let footer = div()
            .border_t_1()
            .border_color(c(p.border))
            .pt(px(12.))
            .pb(px(8.))
            .px(px(if collapsed { 8. } else { 12. }))
            .v_flex()
            .gap(px(2.))
            .when(!collapsed, |d| {
                d.child(
                    div()
                        .id("dash-create-open")
                        .cursor_pointer()
                        .mb(px(6.))
                        .h(px(32.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(c(p.border))
                        .h_flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .font_medium()
                        .text_color(c(p.ink_secondary))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.active_modal = RuntimeModal::CreateInstance;
                            this.rebuild_create_dynamic_inputs(window, cx);
                            cx.notify();
                        }))
                        .child(lucide_icon("plus", 13.5, p.ink_secondary))
                        .child("新建房间"),
                )
            })
            .child(
                div()
                    .id("sb-ops-open")
                    .cursor_pointer()
                    .h(px(34.))
                    .px(px(if collapsed { 0. } else { 10. }))
                    .rounded(px(6.))
                    .h_flex()
                    .items_center()
                    .when(collapsed, |d| d.justify_center())
                    .justify_between()
                    .text_size(px(13.))
                    .font_medium()
                    .text_color(c(p.ink_secondary))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_ops_control_modal(window, cx);
                    }))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(10.))
                            .child(lucide_icon("activity", 15.0, p.ink_secondary))
                            .when(!collapsed, |d| d.child("运维与燃料")),
                    )
                    .when(!collapsed, |d| {
                        d.child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(11.))
                                .text_color(c(p.ink_muted))
                                .child(format!("${today_cost:.2}"))
                                .child(status_dot(ops_dot)),
                        )
                    }),
            )
            .child(
                div()
                    .id("sb-ai-toggle")
                    .cursor_pointer()
                    .h(px(34.))
                    .px(px(if collapsed { 0. } else { 10. }))
                    .rounded(px(6.))
                    .bg(c(if ai_open { p.surface } else { p.rail }))
                    .h_flex()
                    .items_center()
                    .when(collapsed, |d| d.justify_center())
                    .justify_between()
                    .text_size(px(13.))
                    .font_medium()
                    .text_color(c(if ai_open { p.ink } else { p.ink_secondary }))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.page == RuntimePage::Room {
                            this.prefs.runtime_steward_open = !this.prefs.runtime_steward_open;
                            this.save_prefs();
                            if this.prefs.runtime_steward_open {
                                this.refresh_current_room(window, cx);
                            }
                        } else {
                            this.prefs.runtime_fleet_open = !this.prefs.runtime_fleet_open;
                            this.save_prefs();
                            if this.prefs.runtime_fleet_open {
                                this.refresh_fleet_state(cx);
                            }
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(10.))
                            .child(lucide_icon("sparkles", 15.0, if ai_open { p.lav } else { p.ink_secondary }))
                            .when(!collapsed, |d| d.child(if in_room { "本房管家" } else { "总控 AI" })),
                    )
                    .when(!collapsed && !ai_open && ai_alert, |d| d.child(status_dot(p.warn))),
            )
            .child(
                div()
                    .id("dash-import-pkg")
                    .cursor_pointer()
                    .h(px(34.))
                    .px(px(if collapsed { 0. } else { 10. }))
                    .rounded(px(6.))
                    .h_flex()
                    .items_center()
                    .when(collapsed, |d| d.justify_center())
                    .gap(px(10.))
                    .text_size(px(13.))
                    .font_medium()
                    .text_color(c(p.ink_secondary))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_import_package_modal(cx);
                    }))
                    .child(lucide_icon("upload", 15.0, p.ink_secondary))
                    .when(!collapsed, |d| d.child("导入卡带")),
            )
            .child(
                div()
                    .mt(px(6.))
                    .pt(px(8.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .when(collapsed, |d| d.v_flex().items_center().gap(px(6.)))
                    .when(!collapsed, |d| d.h_flex().items_center().justify_between())
                    .child(
                        div()
                            .id("dash-env-pill")
                            .cursor_pointer()
                            .h(px(28.))
                            .px(px(if collapsed { 4. } else { 10. }))
                            .rounded(px(6.))
                            .h_flex()
                            .items_center()
                            .gap(px(7.))
                            .text_size(px(11.5))
                            .text_color(c(if env_ok { p.ink_secondary } else { p.warn }))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_env_health_modal(window, cx);
                            }))
                            .child(status_dot(if env_ok { p.ok } else { p.warn }))
                            .when(!collapsed, |d| d.child(if env_ok { "环境就绪" } else { "待配密钥" })),
                    )
                    .child(
                        div()
                            .id("dash-theme")
                            .cursor_pointer()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = RuntimeModal::ThemeSettings;
                                cx.notify();
                            }))
                            .child(lucide_icon("settings", 15.0, p.ink_muted)),
                    ),
            );

        div()
            .w(px(if collapsed { 56. } else { 216. }))
            .flex_shrink_0()
            .h_full()
            .bg(c(p.rail))
            .v_flex()
            .justify_between()
            .child(header)
            .child(nav_scroll)
            .child(footer)
    }

    /// 1:1 对齐 Figma Make `Overview.tsx`：运行总览（28px H1 + 三段细线 Hero 卡 + KPI 走势图 + 线性房间表 + 最近成品 + 可折叠卡带库）。
    pub fn render_dashboard(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let total_rooms = self.instances.len();
        let active_cnt = self
            .instances
            .iter()
            .filter(|i| i["status"].as_str() == Some("active"))
            .count();
        let paused_cnt = self
            .instances
            .iter()
            .filter(|i| i["status"].as_str() == Some("paused"))
            .count();
        let attn_cnt = self
            .instances
            .iter()
            .filter(|i| {
                i["status"].as_str() == Some("needs_attention")
                    || i["has_active_briefing"].as_bool() == Some(true)
                    || i["missed_pending_count"].as_u64().unwrap_or(0) > 0
                    || i["pending_proposal_count"].as_u64().unwrap_or(0) > 0
            })
            .count();
        let total_rounds: u64 = self
            .instances
            .iter()
            .filter_map(|i| i["total_rounds"].as_u64())
            .sum();
        let env_ok = self
            .env_health
            .as_ref()
            .and_then(|v| v["all_core_ready"].as_bool())
            .unwrap_or(true);

        let u = &self.usage_overview;
        let today_tok = u["today"]["total_tokens"].as_u64().unwrap_or(0);
        let today_cost = u["today"]["est_cost_usd"].as_f64().unwrap_or(0.0);
        let d7_tok = u["last_7d"]["total_tokens"].as_u64().unwrap_or(0);
        let d7_cost = u["last_7d"]["est_cost_usd"].as_f64().unwrap_or(0.0);
        let alert_lvl = u["fleet_alert_level"].as_str().unwrap_or("ok");
        let (lvl_lbl, _) = alert_level_meta(alert_lvl);
        let pct_used = (u["fleet_pct_used"].as_f64().unwrap_or(0.0) / 100.0) as f32;

        // 真实成功率均值
        let rates: Vec<u64> = self
            .instances
            .iter()
            .filter_map(|i| i["recent_success_rate_pct"].as_u64())
            .collect();
        let avg_rate_str = if rates.is_empty() {
            "暂无历史轮次".to_owned()
        } else {
            let avg = rates.iter().sum::<u64>() / rates.len() as u64;
            format!("近轮成功率 {avg}%")
        };

        // 1. 页头
        let page_head = div()
            .h_flex()
            .items_end()
            .justify_between()
            .gap(px(16.))
            .child(
                div()
                    .v_flex()
                    .child(
                        div()
                            .text_size(px(28.))
                            .line_height(px(34.))
                            .font_bold()
                            .text_color(c(p.ink))
                            .child("运行总览"),
                    )
                    .child(
                        div()
                            .mt(px(6.))
                            .text_size(px(13.))
                            .text_color(c(p.ink_muted))
                            .child("24 小时自动巡航产线、资源消耗与最新成品。"),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("dash-refresh")
                            .cursor_pointer()
                            .w(px(32.))
                            .h(px(32.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| this.refresh_dashboard(cx)))
                            .child(lucide_icon("refresh-cw", 15.0, p.ink_muted)),
                    )
                    .child(
                        div()
                            .id("ov-create-btn")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.active_modal = RuntimeModal::CreateInstance;
                                this.rebuild_create_dynamic_inputs(window, cx);
                                cx.notify();
                            }))
                            .child(btn_mono(None, "新建房间", p)),
                    ),
            );

        // 2. Hero 状态主卡
        let active_frac = if total_rooms == 0 {
            0.0
        } else {
            active_cnt as f32 / total_rooms as f32
        };
        let fuel_bar_col = if alert_lvl == "critical" {
            p.err
        } else if alert_lvl == "warn" {
            p.warn
        } else {
            p.accent
        };
        let fuel_frac = if pct_used > 0.01 {
            pct_used.clamp(0.04, 1.0)
        } else if today_tok > 0 || today_cost > 0.0 {
            0.12
        } else {
            0.04
        };
        let hero_title = if total_rooms == 0 {
            "还没有值班产线".to_owned()
        } else if attn_cnt > 0 {
            format!("{active_cnt} 条产线值班中 · {attn_cnt} 项需关注")
        } else if active_cnt > 0 {
            format!("{active_cnt} 条产线值班中")
        } else {
            "所有产线已暂停".to_owned()
        };
        let d7_str = if d7_cost >= 0.0001 {
            format!("${d7_cost:.2}")
        } else if d7_tok > 0 {
            format_tokens_compact(d7_tok)
        } else {
            "$0.00".to_owned()
        };

        let hero_card = div()
            .rounded(px(12.))
            .border_1()
            .border_color(c(p.border))
            .bg(c(p.surface))
            .overflow_hidden()
            .v_flex()
            .child(
                div()
                    .px(px(28.))
                    .pt(px(24.))
                    .pb(px(24.))
                    .v_flex()
                    .child(
                        div()
                            .h_flex()
                            .items_start()
                            .justify_between()
                            .gap(px(16.))
                            .child(
                                div()
                                    .v_flex()
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .child(status_dot(if attn_cnt > 0 {
                                                p.warn
                                            } else if active_cnt > 0 {
                                                p.accent
                                            } else {
                                                p.ink_muted
                                            }))
                                            .child(
                                                div()
                                                    .text_size(px(18.))
                                                    .font_semibold()
                                                    .text_color(c(p.ink))
                                                    .child(hero_title),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .mt(px(6.))
                                            .text_size(px(13.))
                                            .text_color(c(p.ink_muted))
                                            .child("定时任务在后台静默运行，关闭窗口自动收进托盘。"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("hero-ops-btn")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_ops_control_modal(window, cx);
                                    }))
                                    .child(
                                        btn_outline(None, "运维中心", p)
                                            .child(lucide_icon("arrow-up-right", 13.0, p.ink_muted)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(24.))
                            .h_flex()
                            .gap(px(20.))
                            .child(progress_segment(
                                if env_ok { 1.0 } else { 0.35 },
                                "运行环境",
                                if env_ok { "密钥就绪".into() } else { "待配密钥".into() },
                                if env_ok { p.accent } else { p.warn },
                                p,
                            ))
                            .child(progress_segment(
                                active_frac,
                                "在岗产线",
                                format!("{active_cnt} / {total_rooms} 房"),
                                if active_cnt > 0 { p.accent } else { p.border_strong },
                                p,
                            ))
                            .child(progress_segment(
                                fuel_frac,
                                "今日燃料",
                                if today_cost >= 0.0001 {
                                    format!("${today_cost:.2}（{lvl_lbl}）")
                                } else {
                                    format!("$0.00（{lvl_lbl}）")
                                },
                                fuel_bar_col,
                                p,
                            )),
                    ),
            )
            .child(
                div()
                    .border_t_1()
                    .border_color(c(p.border))
                    .px(px(28.))
                    .py(px(20.))
                    .h_flex()
                    .gap(px(24.))
                    .child(kpi_block(
                        "累计产出",
                        total_rounds.to_string(),
                        Some("轮"),
                        avg_rate_str,
                        None,
                        None,
                        p,
                    ))
                    .child(div().w(px(1.)).h(px(56.)).bg(c(p.border)))
                    .child(
                        div()
                            .id("hero-kpi-fuel")
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_ops_control_modal(window, cx);
                            }))
                            .child(kpi_block(
                                "近 7 日消耗",
                                d7_str,
                                None,
                                if d7_tok > 0 {
                                    format!("{} tok · {lvl_lbl}", format_tokens_compact(d7_tok))
                                } else {
                                    format!("预算：{lvl_lbl}")
                                },
                                None,
                                if alert_lvl == "critical" {
                                    Some(p.err)
                                } else if alert_lvl == "warn" {
                                    Some(p.warn)
                                } else {
                                    None
                                },
                                p,
                            )),
                    )
                    .child(div().w(px(1.)).h(px(56.)).bg(c(p.border)))
                    .child(
                        div()
                            .id("hero-kpi-cards")
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.catalog_expanded = !this.catalog_expanded;
                                cx.notify();
                            }))
                            .child(kpi_block(
                                "卡带库存",
                                self.catalog_cards.len().to_string(),
                                Some("张"),
                                "支持零停机热切换".into(),
                                None,
                                None,
                                p,
                            )),
                    ),
            );

        // 3. Linear 风格单表产线房间列表
        let filtered: Vec<_> = self
            .instances
            .iter()
            .filter(|inst| {
                let st = inst["status"].as_str().unwrap_or("");
                match self.dash_filter {
                    DashFilter::All => true,
                    DashFilter::Active => st == "active",
                    DashFilter::Paused => st == "paused",
                    DashFilter::Attention => {
                        st == "needs_attention"
                            || inst["has_active_briefing"].as_bool() == Some(true)
                            || inst["missed_pending_count"].as_u64().unwrap_or(0) > 0
                            || inst["pending_proposal_count"].as_u64().unwrap_or(0) > 0
                    }
                }
            })
            .cloned()
            .collect();

        let rooms_head = div()
            .mb(px(12.))
            .h_flex()
            .items_center()
            .justify_between()
            .child(section_head("产线房间", Some(total_rooms.to_string()), p))
            .child(
                div().h_flex().items_center().gap(px(16.)).children(
                    [
                        (DashFilter::All, "全部", total_rooms),
                        (DashFilter::Active, "运行中", active_cnt),
                        (DashFilter::Attention, "需关注", attn_cnt),
                        (DashFilter::Paused, "已暂停", paused_cnt),
                    ]
                    .into_iter()
                    .map(|(f, lbl, cnt)| {
                        let active = self.dash_filter == f;
                        div()
                            .id(SharedString::from(format!("dfilter-{lbl}")))
                            .cursor_pointer()
                            .h_flex()
                            .items_baseline()
                            .gap(px(4.))
                            .text_size(px(12.5))
                            .font_medium()
                            .text_color(c(if active { p.ink } else { p.ink_muted }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dash_filter = f;
                                cx.notify();
                            }))
                            .child(lbl)
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(c(p.ink_muted))
                                    .child(cnt.to_string()),
                            )
                    }),
                ),
            );

        let mut rooms_table = div()
            .rounded(px(12.))
            .border_1()
            .border_color(c(p.border))
            .bg(c(p.surface))
            .overflow_hidden()
            .v_flex()
            .child(
                div()
                    .h(px(36.))
                    .px(px(20.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .bg(c(p.rail))
                    .h_flex()
                    .items_center()
                    .gap(px(16.))
                    .text_size(px(11.))
                    .font_medium()
                    .text_color(c(p.ink_muted))
                    .child(div().flex_1().pl(px(22.)).child("房间"))
                    .child(div().w(px(112.)).child("近况"))
                    .child(div().w(px(76.)).flex().justify_end().child("轮次"))
                    .child(div().w(px(76.)).child(""))
                    .child(div().w(px(16.))),
            );

        if filtered.is_empty() {
            rooms_table = rooms_table.child(
                div()
                    .h(px(72.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .text_color(c(p.ink_muted))
                    .child(if total_rooms == 0 {
                        "还没有产线房间，点击右上角「新建房间」开始。"
                    } else {
                        "没有符合条件的房间"
                    }),
            );
        } else {
            for (idx, inst) in filtered.into_iter().enumerate() {
                let id = inst["id"].as_str().unwrap_or("").to_owned();
                let name = inst["name"].as_str().unwrap_or("未命名房间").to_owned();
                let card_id = inst["card_id"].as_str().unwrap_or("").to_owned();
                let card_title = self
                    .catalog_cards
                    .iter()
                    .find(|c| c["id"].as_str() == Some(card_id.as_str()))
                    .and_then(|c| c["title"].as_str())
                    .unwrap_or(&card_id)
                    .to_owned();
                let status = inst["status"].as_str().unwrap_or("paused").to_owned();
                let is_running = self.live_running_instance.as_deref() == Some(id.as_str());
                let pending_props = inst["pending_proposal_count"].as_u64().unwrap_or(0);
                let missed = inst["missed_pending_count"].as_u64().unwrap_or(0);
                let has_attn = status == "needs_attention" || pending_props > 0 || missed > 0;
                let rounds = inst["total_rounds"].as_u64().unwrap_or(0);
                let trigger_txt = format_trigger_short(&inst["trigger"]);
                let time_txt = inst["trigger"]["next_due_epoch"]
                    .as_u64()
                    .map(|e| format!("下次 {}", format_epoch_short(e)))
                    .unwrap_or_else(|| if status == "paused" { "已暂停".into() } else { "待触发".into() });
                let sub = format!("{card_title} · {trigger_txt} · {time_txt}");

                let dot_col = if is_running {
                    p.lav
                } else if status == "active" {
                    p.ok
                } else if has_attn {
                    p.warn
                } else {
                    p.ink_muted
                };
                // 真实活动条数据（基于总轮数与告警状态）
                let mut bars = [0i32; 16];
                let fill_n = (rounds as usize).min(16);
                for (bi, slot) in bars.iter_mut().enumerate() {
                    if bi >= 16 - fill_n {
                        *slot = if bi == 15 && has_attn { -1 } else { ((bi % 3) as i32) + 2 };
                    }
                }
                let id_row = id.clone();
                let id_run = id.clone();

                rooms_table = rooms_table.child(
                    div()
                        .id(SharedString::from(format!("room-card-{idx}")))
                        .cursor_pointer()
                        .h(px(64.))
                        .px(px(20.))
                        .when(idx > 0, |d| d.border_t_1().border_color(c(p.border)))
                        .h_flex()
                        .items_center()
                        .gap(px(16.))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_instance_room(id_row.clone(), window, cx);
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .h_flex()
                                .items_center()
                                .gap(px(14.))
                                .child(status_dot(dot_col))
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex_1()
                                        .v_flex()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(14.))
                                                .font_semibold()
                                                .text_color(c(p.ink))
                                                .child(name),
                                        )
                                        .child(
                                            div()
                                                .mt(px(3.))
                                                .h_flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .text_size(px(12.))
                                                .text_color(c(if is_running { p.lav } else { p.ink_muted }))
                                                .child(div().truncate().child(if is_running {
                                                    "正在执行中…".to_owned()
                                                } else {
                                                    sub
                                                }))
                                                .when(!is_running && has_attn, |d| {
                                                    d.child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .text_color(c(p.warn))
                                                            .child("· 需关注"),
                                                    )
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .w(px(112.))
                                .child(mini_activity_strip(&bars, status == "paused", p)),
                        )
                        .child(
                            div()
                                .w(px(76.))
                                .v_flex()
                                .items_end()
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_medium()
                                        .text_color(c(p.ink))
                                        .child(format!("{rounds} 轮")),
                                )
                                .child({
                                    let (st_lbl, st_col) = if status == "active" {
                                        ("值班中", p.ok)
                                    } else if status == "needs_attention" {
                                        ("需关注", p.warn)
                                    } else {
                                        ("已暂停", p.ink_muted)
                                    };
                                    div()
                                        .text_size(px(11.))
                                        .text_color(c(st_col))
                                        .child(st_lbl)
                                }),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("rc-wake-{idx}")))
                                .w(px(76.))
                                .h(px(28.))
                                .rounded(px(6.))
                                .border_1()
                                .border_color(c(p.border))
                                .bg(c(p.page))
                                .cursor_pointer()
                                .h_flex()
                                .items_center()
                                .justify_center()
                                .gap(px(5.))
                                .text_size(px(12.))
                                .font_medium()
                                .text_color(c(if is_running { p.ink_muted } else { p.ink }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.trigger_wake_now(id_run.clone(), cx);
                                }))
                                .child(lucide_icon("play", 10.5, if is_running { p.ink_muted } else { p.ink }))
                                .child(if is_running { "运行中" } else { "运行" }),
                        )
                        .child(lucide_icon("chevron-right", 16.0, p.ink_muted)),
                );
            }
        }

        let rooms_section = div().v_flex().child(rooms_head).child(rooms_table);

        // 4. 最近成品（单容器 64px 行）
        let mut deliv_rows: Vec<(Value, String, Vec<String>, bool, String)> = self
            .instances
            .iter()
            .filter_map(|inst| {
                let outs = inst["last_succeeded_round"]["outputs_summary"]
                    .as_array()
                    .filter(|a| !a.is_empty())?;
                let rid = inst["last_succeeded_round"]["round_id"]
                    .as_str()
                    .unwrap_or("")
                    .to_owned();
                let (imgs, has_vid, title, _specs) =
                    extract_deliverable_info(outs, if rid.is_empty() { "最新成品" } else { &rid });
                Some((inst.clone(), rid, imgs, has_vid, title))
            })
            .collect();
        deliv_rows.sort_by(|a, b| {
            let ta = a.0["last_succeeded_round"]["timestamp_epoch"].as_u64().unwrap_or(0);
            let tb = b.0["last_succeeded_round"]["timestamp_epoch"].as_u64().unwrap_or(0);
            tb.cmp(&ta)
        });
        deliv_rows.truncate(3);

        let recent_section = if deliv_rows.is_empty() {
            None
        } else {
            let cnt = deliv_rows.len();
            let mut list = div()
                .rounded(px(12.))
                .border_1()
                .border_color(c(p.border))
                .bg(c(p.surface))
                .overflow_hidden()
                .v_flex();
            for (di, (inst, rid, imgs, has_vid, title)) in deliv_rows.into_iter().enumerate() {
                let iid = inst["id"].as_str().unwrap_or("").to_owned();
                let rid_card = if rid.is_empty() { None } else { Some(rid.clone()) };
                let rname = inst["name"].as_str().unwrap_or("").to_owned();
                let ts = inst["last_succeeded_round"]["timestamp_epoch"]
                    .as_u64()
                    .map(format_epoch_short)
                    .unwrap_or_default();
                let dur = inst["last_succeeded_round"]["duration_ms"]
                    .as_u64()
                    .map(format_duration_ms)
                    .unwrap_or_default();
                let thumb_p = imgs.first().cloned();
                list = list.child(
                    div()
                        .id(SharedString::from(format!("deliv-card-{di}")))
                        .cursor_pointer()
                        .h(px(64.))
                        .px(px(16.))
                        .when(di > 0, |d| d.border_t_1().border_color(c(p.border)))
                        .h_flex()
                        .items_center()
                        .gap(px(14.))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_instance_room_at_round(iid.clone(), rid_card.clone(), window, cx);
                        }))
                        .child(
                            div()
                                .w(px(40.))
                                .h(px(40.))
                                .flex_shrink_0()
                                .rounded(px(6.))
                                .border_1()
                                .border_color(c(p.border))
                                .bg(c(p.recess))
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(if let Some(tp) = thumb_p {
                                    if let Some(thumb_pb) = self.thumb_or_queue(&tp, 160, cx) {
                                        div().size_full().child(img(thumb_pb).w_full().h_full().object_fit(ObjectFit::Cover)).into_any_element()
                                    } else {
                                        lucide_icon(if has_vid { "play" } else { "images" }, 14.0, p.ink_muted).into_any_element()
                                    }
                                } else {
                                    lucide_icon(if has_vid { "play" } else { "book-open" }, 14.0, p.ink_muted).into_any_element()
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .v_flex()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(13.5))
                                        .font_medium()
                                        .text_color(c(p.ink))
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .mt(px(3.))
                                        .h_flex()
                                        .gap(px(6.))
                                        .text_size(px(11.5))
                                        .text_color(c(p.ink_muted))
                                        .child(div().text_color(c(p.ink_secondary)).child(rname))
                                        .when(!ts.is_empty(), |d| d.child(format!("· {ts}")))
                                        .when(!dur.is_empty(), |d| d.child(format!("· 耗时 {dur}"))),
                                ),
                        )
                        .child(lucide_icon("chevron-right", 16.0, p.ink_muted)),
                );
            }
            Some(
                div()
                    .v_flex()
                    .child(div().mb(px(12.)).child(section_head("最近成品", Some(format!("共 {cnt} 份")), p)))
                    .child(list),
            )
        };

        // 5. 可折叠卡带库（单卡）
        let show_lib = self.catalog_expanded || total_rooms == 0;
        let mut templates_card = div()
            .rounded(px(12.))
            .border_1()
            .border_color(c(p.border))
            .bg(c(p.surface))
            .overflow_hidden()
            .v_flex()
            .child(
                div()
                    .id("dash-catalog-toggle")
                    .cursor_pointer()
                    .h(px(48.))
                    .px(px(16.))
                    .h_flex()
                    .items_center()
                    .gap(px(12.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.catalog_expanded = !this.catalog_expanded;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.page))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(lucide_icon("layers", 14.0, p.ink_secondary)),
                    )
                    .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child("卡带库"))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(c(p.ink_muted))
                            .child(format!("{} 张已装载 · 点击任意卡带新建房间", self.catalog_cards.len())),
                    )
                    .child(lucide_icon(if show_lib { "chevron-up" } else { "chevron-down" }, 15.0, p.ink_muted)),
            );
        if show_lib {
            for (cidx, card) in self.catalog_cards.iter().enumerate() {
                let cid = card["id"].as_str().unwrap_or("").to_owned();
                let title = card["title"].as_str().unwrap_or(&cid).to_owned();
                let summary = card["summary"].as_str().unwrap_or("").to_owned();
                templates_card = templates_card.child(
                    div()
                        .id(SharedString::from(format!("tpl-new-{cidx}")))
                        .cursor_pointer()
                        .h(px(56.))
                        .pl(px(56.))
                        .pr(px(16.))
                        .border_t_1()
                        .border_color(c(p.border))
                        .h_flex()
                        .items_center()
                        .gap(px(14.))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.create_card_idx = cidx;
                            this.active_modal = RuntimeModal::CreateInstance;
                            this.rebuild_create_dynamic_inputs(window, cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .v_flex()
                                .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child(title))
                                .when(!summary.is_empty(), |d| {
                                    let short: String = summary.chars().take(52).collect();
                                    d.child(div().mt(px(2.)).truncate().text_size(px(11.5)).text_color(c(p.ink_muted)).child(short))
                                }),
                        )
                        .child(div().text_size(px(11.5)).text_color(c(p.accent)).child("+ 建房")),
                );
            }
        }

        let ops_alert = self.render_ops_alert_banner_if_needed(cx);

        div().size_full().bg(c(p.page)).child(
            div()
                .size_full()
                .child(
                    div()
                        .w_full()
                        .max_w(px(880.))
                        .mx_auto()
                        .px(px(36.))
                        .pt(px(36.))
                        .pb(px(56.))
                        .v_flex()
                        .gap(px(32.))
                        .child(page_head)
                        .when_some(ops_alert, |d, a| d.child(a))
                        .child(hero_card)
                        .child(rooms_section)
                        .when_some(recent_section, |d, s| d.child(s))
                        .child(templates_card),
                )
                .overflow_y_scrollbar(),
        )
    }

    /// 1:1 渲染 `运行台.zip/src/components/AIDrawer.tsx` 全局总控 AI 浮岛抽屉。
    pub fn render_fleet_drawer(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let fleet_state = &self.fleet_overview["fleet_state"];
        let msgs = fleet_state["messages"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let proposals: Vec<Value> = fleet_state["pending_proposals"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|pr| pr["status"].as_str() == Some("pending"))
            .collect();
        let chips = ["今日简报", "燃料去哪了", "哪个房间最值"];

        div()
            .w(px(340.))
            .h_full()
            .bg(c(p.rail))
            .v_flex()
            // 56px 顶栏（Sparkles lav + 总控 AI + 副标 + 引擎 + ×）
            .child(
                div()
                    .h(px(56.))
                    .flex_shrink_0()
                    .px(px(16.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(lucide_icon("sparkles", 15.0, p.lav))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .v_flex()
                            .child(div().text_size(px(13.)).font_semibold().text_color(c(p.ink)).child("总控 AI"))
                            .child(div().truncate().text_size(px(11.)).text_color(c(p.ink_muted)).child("统管所有产线房间")),
                    )
                    .child(
                        div()
                            .id("fleet-eng-btn")
                            .cursor_pointer()
                            .px(px(7.))
                            .py(px(3.))
                            .rounded(px(5.))
                            .text_size(px(11.))
                            .text_color(c(p.ink_muted))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_steward_engine_modal(window, cx);
                            }))
                            .child("引擎"),
                    )
                    .child(
                        div()
                            .id("fleet-close-btn")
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
                                this.prefs.runtime_fleet_open = false;
                                this.save_prefs();
                                cx.notify();
                            }))
                            .child("×"),
                    ),
            )
            // 对话流 + 待批准提案
            .child(
                div()
                    .id("fleet-chat-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(16.))
                    .py(px(16.))
                    .v_flex()
                    .gap(px(14.))
                    .track_scroll(&self.fleet_scroll)
                    .vertical_scrollbar(&self.fleet_scroll)
                    .children(proposals.into_iter().enumerate().map(|(i, pr)| {
                        let pid = pr["proposal_id"]
                            .as_str()
                            .or_else(|| pr["id"].as_str())
                            .unwrap_or("")
                            .to_owned();
                        let pid_a = pid.clone();
                        let pid_r = pid.clone();
                        let title = pr["title"]
                            .as_str()
                            .or_else(|| pr["summary"].as_str())
                            .unwrap_or("待批准提案")
                            .to_owned();
                        let detail_txt = pr["summary"]
                            .as_str()
                            .or_else(|| pr["risk_note"].as_str())
                            .unwrap_or("批准后将在下一轮生效")
                            .to_owned();
                        div()
                            .rounded(px(12.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .p(px(14.))
                            .v_flex()
                            .gap(px(6.))
                            .child(div().text_size(px(11.)).font_medium().text_color(c(p.ink_muted)).child("待批准提案"))
                            .child(div().text_size(px(13.)).font_semibold().text_color(c(p.ink)).child(title))
                            .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child(detail_txt))
                            .child(
                                div()
                                    .mt(px(6.))
                                    .h_flex()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("fp-ok-{i}")))
                                            .flex_1()
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.decide_proposal("fleet", pid_a.clone(), "confirm", cx);
                                            }))
                                            .child(btn_mono(None, "批准", p).w_full().h(px(28.)).text_size(px(12.))),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("fp-no-{i}")))
                                            .flex_1()
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.decide_proposal("fleet", pid_r.clone(), "reject", cx);
                                            }))
                                            .child(btn_outline(None, "驳回", p).w_full().h(px(28.)).text_size(px(12.))),
                                    ),
                            )
                    }))
                    .when(msgs.is_empty(), |d| {
                        d.child(
                            div()
                                .rounded(px(12.))
                                .border_1()
                                .border_color(c(p.border))
                                .bg(c(p.surface))
                                .px(px(14.))
                                .py(px(12.))
                                .text_size(px(12.5))
                                .text_color(c(p.ink_secondary))
                                .child("我是总控 AI，已接入所有产线房间状态、资源消耗与排程。点下方快捷提示或直接提问。"),
                        )
                    })
                    .children(msgs.into_iter().enumerate().map(|(mi, m)| {
                        let is_user = m["role"].as_str() == Some("user");
                        let text = unwrap_steward_message(
                            m["text"].as_str().or_else(|| m["content"].as_str()).unwrap_or(""),
                        );
                        div()
                            .v_flex()
                            .when(is_user, |d| d.items_end())
                            .when(!is_user, |d| d.items_start())
                            .child(if is_user {
                                div()
                                    .max_w(px(270.))
                                    .rounded(px(12.))
                                    .bg(c(p.cta_bg))
                                    .px(px(14.))
                                    .py(px(10.))
                                    .text_size(px(13.))
                                    .text_color(c(p.cta_fg))
                                    .child(text)
                            } else {
                                div()
                                    .max_w(px(285.))
                                    .rounded(px(12.))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .bg(c(p.surface))
                                    .px(px(14.))
                                    .py(px(10.))
                                    .child(selectable_markdown(SharedString::from(format!("fl-md-{mi}")), text))
                            })
                    }))
                    .when_some(self.busy_label.clone(), |d, lbl| {
                        d.child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.))
                                .text_color(c(p.ink_muted))
                                .child(lucide_icon("loader-circle", 13.0, p.lav))
                                .child(lbl),
                        )
                    }),
            )
            // 底部快捷芯片 + 极简输入药丸
            .child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(c(p.border))
                    .p(px(12.))
                    .v_flex()
                    .gap(px(10.))
                    .child(
                        div().flex().flex_wrap().gap(px(6.)).children(
                            chips.into_iter().enumerate().map(|(ci, chip)| {
                                div()
                                    .id(SharedString::from(format!("fchip-{ci}")))
                                    .cursor_pointer()
                                    .h(px(28.))
                                    .px(px(10.))
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .h_flex()
                                    .items_center()
                                    .text_size(px(12.))
                                    .text_color(c(p.ink_secondary))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.send_fleet_message(Some(chip.to_owned()), window, cx);
                                    }))
                                    .child(chip)
                            }),
                        ),
                    )
                    .child(
                        div()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.recess))
                            .p(px(4.))
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .child(div().flex_1().min_w_0().child(Input::new(&self.fleet_chat_input)))
                            .child(
                                div()
                                    .id("fleet-send")
                                    .cursor_pointer()
                                    .w(px(28.))
                                    .h(px(28.))
                                    .rounded(px(6.))
                                    .bg(c(p.cta_bg))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.send_fleet_message(None, window, cx);
                                    }))
                                    .child(lucide_icon("arrow-up", 14.0, p.cta_fg)),
                            ),
                    ),
            )
    }
}
