//! 页面 1：1:1 还原 GitHub origin/main desktop/ui/runtime.html + common.css 运行台首页（完整供应链余粮、倒计时/定量、下游联动、提案告警、双图成品直达与全功能总控 AI）。

use crate::runtime_app::RuntimeDeskApp;
use crate::runtime_app::state::*;
use crate::theme::c;
use crate::widgets::{
    icon_label, lucide_icon, micro_badge, selectable_markdown, status_dot, unwrap_steward_message,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, StyledExt};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, InteractiveElement, ObjectFit, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, StyledImage as _, Window, div, img, px,
};
use serde_json::Value;
use std::path::PathBuf;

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
    pub fn render_dashboard(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let active_cnt = self
            .instances
            .iter()
            .filter(|i| i["status"].as_str() == Some("active"))
            .count();
        let briefing_cnt = self
            .instances
            .iter()
            .filter(|i| i["has_active_briefing"].as_bool() == Some(true))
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
        let fleet_alert_cnt = pending_fleet_proposals + briefing_cnt;

        let env_ok = self
            .env_health
            .as_ref()
            .and_then(|v| v["all_core_ready"].as_bool())
            .unwrap_or(true);

        // ===== 1. 原版 48px 单层清爽顶栏（无 macOS 三点） =====
        let topbar = div()
            .h(px(48.))
            .px(px(14.))
            .bg(c(p.surface))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("dash-fleet-toggle")
                            .cursor_pointer()
                            .px(px(8.))
                            .py(px(5.))
                            .rounded(px(6.))
                            .bg(c(if self.prefs.runtime_fleet_open { p.accent_soft } else { p.surface }))
                            .h_flex()
                            .items_center()
                            .gap(px(5.))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(if self.prefs.runtime_fleet_open { p.accent } else { p.ink_secondary }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefs.runtime_fleet_open = !this.prefs.runtime_fleet_open;
                                this.save_prefs();
                                if this.prefs.runtime_fleet_open {
                                    this.refresh_fleet_state(cx);
                                }
                                cx.notify();
                            }))
                            .child(icon_label(
                                if self.prefs.runtime_fleet_open {
                                    "panel-left-close"
                                } else {
                                    "panel-left-open"
                                },
                                13.0,
                                if self.prefs.runtime_fleet_open { p.accent } else { p.ink_secondary },
                                if self.prefs.runtime_fleet_open { "收起总控 AI" } else { "总控 AI" },
                                5.0,
                            ))
                            .when(!self.prefs.runtime_fleet_open && fleet_alert_cnt > 0, |d| {
                                d.child(micro_badge(
                                    format!("{fleet_alert_cnt}"),
                                    p.err,
                                    p.err_soft,
                                    p.err_border,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(7.))
                            .child(
                                div()
                                    .w(px(23.))
                                    .h(px(23.))
                                    .rounded(px(6.))
                                    .bg(c(0x0F172A))
                                    .border_1()
                                    .border_color(c(p.ok_border))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(lucide_icon("play", 11.5, 0x34D399)),
                            )
                            .child(div().font_bold().text_sm().text_color(c(p.ink)).child("CartridgeFlow"))
                            .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("运行台")),
                    )
                    .child(
                        div()
                            .ml(px(6.))
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .px(px(8.))
                                    .py(px(2.))
                                    .rounded(px(99.))
                                    .bg(c(p.recess))
                                    .h_flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_xs()
                                    .text_color(c(p.ink_muted))
                                    .child(status_dot(if active_cnt > 0 { p.ok } else { p.ink_muted }))
                                    .child(format!("在岗 {active_cnt} 房")),
                            )
                            .child(
                                div()
                                    .px(px(8.))
                                    .py(px(2.))
                                    .rounded(px(99.))
                                    .bg(c(p.recess))
                                    .text_xs()
                                    .text_color(c(p.ink_muted))
                                    .child(format!("累计 {total_rounds} 轮")),
                            )
                            .when(briefing_cnt > 0, |d| {
                                d.child(
                                    div()
                                        .px(px(8.))
                                        .py(px(2.))
                                        .rounded(px(99.))
                                        .bg(c(p.accent_soft))
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(c(p.accent))
                                        .child(format!("简报 {briefing_cnt}")),
                                )
                            })
                            .when(attn_cnt > 0, |d| {
                                d.child(
                                    div()
                                        .px(px(8.))
                                        .py(px(2.))
                                        .rounded(px(99.))
                                        .bg(c(p.err_soft))
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(c(p.err))
                                        .child(format!("需关注 {attn_cnt}")),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("dash-env-pill")
                            .cursor_pointer()
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_env_health_modal(window, cx);
                            }))
                            .child(status_dot(if env_ok { p.ok } else { p.warn }))
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(p.ink_secondary))
                                    .child(if env_ok { "环境就绪" } else { "检查密钥" }),
                            ),
                    )
                    .child(
                        div()
                            .id("dash-refresh")
                            .cursor_pointer()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(7.))
                            .bg(c(p.surface_soft))
                            .border_1()
                            .border_color(c(p.border))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| this.refresh_dashboard(cx)))
                            .child(lucide_icon("refresh-cw", 13.5, p.ink_secondary)),
                    )
                    .child(
                        div()
                            .id("dash-theme")
                            .cursor_pointer()
                            .w(px(28.))
                            .h(px(28.))
                            .rounded(px(7.))
                            .bg(c(p.surface_soft))
                            .border_1()
                            .border_color(c(p.border))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = RuntimeModal::ThemeSettings;
                                cx.notify();
                            }))
                            .child(lucide_icon("settings", 14.0, p.ink_secondary)),
                    )
                    .child(
                        div()
                            .id("dash-import-pkg")
                            .cursor_pointer()
                            .px(px(9.))
                            .py(px(5.))
                            .rounded(px(7.))
                            .bg(c(p.surface_soft))
                            .border_1()
                            .border_color(c(p.border_strong))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(p.ink))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_import_package_modal(cx);
                            }))
                            .child(icon_label("upload", 12.5, p.accent, "导入卡带", 4.5)),
                    )
                    .child(
                        div()
                            .id("dash-create-open")
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(7.))
                            .bg(c(p.accent))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(0xFFFFFF))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.active_modal = RuntimeModal::CreateInstance;
                                this.rebuild_create_dynamic_inputs(window, cx);
                                cx.notify();
                            }))
                            .child(icon_label("plus", 13.0, 0xFFFFFF, "新建房间", 4.0)),
                    ),
            );

        // ===== 2. 区块 1：产线房间 =====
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
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_sm().font_bold().text_color(c(p.ink)).child("产线房间"))
                    .child(
                        div()
                            .px(px(7.))
                            .py(px(1.))
                            .rounded(px(99.))
                            .bg(c(p.recess))
                            .text_xs()
                            .font_bold()
                            .text_color(c(p.ink_muted))
                            .child(format!("{}", self.instances.len())),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .gap(px(2.))
                    .p(px(2.))
                    .rounded(px(7.))
                    .bg(c(p.recess))
                    .children([
                        (DashFilter::All, "全部"),
                        (DashFilter::Active, "运行中"),
                        (DashFilter::Attention, "需关注"),
                        (DashFilter::Paused, "已暂停"),
                    ]
                    .into_iter()
                    .map(|(f, lbl)| {
                        let active = self.dash_filter == f;
                        div()
                            .id(SharedString::from(format!("dfilter-{lbl}")))
                            .cursor_pointer()
                            .px(px(9.))
                            .py(px(3.))
                            .rounded(px(5.))
                            .bg(c(if active { p.surface } else { p.recess }))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(if active { p.ink } else { p.ink_muted }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dash_filter = f;
                                cx.notify();
                            }))
                            .child(lbl)
                    })),
            );

        let room_cards = if filtered.is_empty() {
            div()
                .p(px(24.))
                .rounded(px(11.))
                .bg(c(p.surface))
                .border_1()
                .border_color(c(p.border))
                .h_flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().text_color(c(p.ink_muted)).child(
                    if self.instances.is_empty() {
                        "还没有产线房间，选一张卡带即可一键开启全自动巡航。"
                    } else {
                        "当前筛选条件下暂无匹配房间，可切回『全部』或新建产线房间。"
                    },
                ))
                .child(
                    Button::new("empty-create-room")
                        .small()
                        .primary()
                        .label("+ 新建产线房间")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.active_modal = RuntimeModal::CreateInstance;
                            this.rebuild_create_dynamic_inputs(window, cx);
                            cx.notify();
                        })),
                )
        } else {
            div().flex().flex_wrap().gap(px(14.)).children(
                filtered.into_iter().enumerate().map(|(idx, inst)| {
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
                    let pending_props = inst["pending_proposal_count"].as_u64().unwrap_or(0);
                    let has_alert = status == "needs_attention"
                        || inst["has_active_briefing"].as_bool() == Some(true)
                        || inst["missed_pending_count"].as_u64().unwrap_or(0) > 0
                        || pending_props > 0;
                    let rounds = inst["total_rounds"].as_u64().unwrap_or(0);
                    let rate_pct = inst["recent_success_rate_pct"].as_u64();
                    let trigger_txt = format_trigger_short(&inst["trigger"]);
                    let notice = inst["briefing_summary"]
                        .as_str()
                        .or_else(|| inst["notice"].as_str())
                        .unwrap_or("")
                        .to_owned();
                    let last_round_st = inst["last_round_status"].as_str().unwrap_or("");
                    let last_round_failed_or_cancelled = matches!(
                        last_round_st,
                        "failed" | "cancelled" | "unknown" | "error"
                    ) || notice.contains("中止于")
                        || notice.contains("run.cancelled")
                        || notice.contains("遇到中断")
                        || notice.contains("执行失败")
                        || notice.contains("未知态");
                    let notice_is_success = !last_round_failed_or_cancelled
                        && (notice.contains("状态: succeeded")
                            || notice.contains("状态：succeeded")
                            || notice.contains("本轮执行成功"));
                    let is_err_alert = (status == "needs_attention" && !notice_is_success)
                        || last_round_failed_or_cancelled;
                    let is_info_notice = !notice.is_empty()
                        && (has_alert
                            || status == "needs_attention"
                            || last_round_failed_or_cancelled
                            || inst["has_active_briefing"].as_bool() == Some(true));
                    let rate_has_cancel_mismatch = rate_pct == Some(100) && last_round_failed_or_cancelled;
                    let last_outs = inst["last_succeeded_round"]["outputs_summary"]
                        .as_array()
                        .or_else(|| inst["last_outputs"].as_array())
                        .cloned()
                        .unwrap_or_default();
                    let (thumb_imgs, _has_vid, latest_headline, latest_meta) =
                        extract_deliverable_info(&last_outs, "");
                    let thumb_path = thumb_imgs.first().cloned();

                    // 限时倒计时、定量余轮、跨房下游联动、供应链共享余粮
                    let ttl_badge = inst["watchdog"]["auto_pause_at_epoch"]
                        .as_u64()
                        .filter(|&ep| ep > now_epoch_secs())
                        .map(|ep| format!("⏱ {}", format_countdown(ep)));
                    let quota_badge = inst["watchdog"]["max_rounds_remaining"]
                        .as_u64()
                        .filter(|&n| n > 0)
                        .map(|n| format!("定量剩 {n} 轮"));
                    let wake_badge = inst["watchdog"]["on_complete_wake_instance_id"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .map(|wid| {
                            let wname = self.instance_name_by_id(wid).unwrap_or_else(|| wid.to_owned());
                            format!("⇢ 联动「{wname}」")
                        });
                    let supply_badge = supply_chain_for_card(&self.supply_chain, &card_id).map(
                        |(fresh, unbroad, pinned, eps)| {
                            if pinned > 0 {
                                format!("24h新料 {fresh} · 待播 {unbroad} · 必讲 {pinned}（够出 {eps} 期）")
                            } else {
                                format!("24h新料 {fresh} · 待播 {unbroad}（够出 {eps} 期）")
                            }
                        },
                    );

                    let dot_color = match status.as_str() {
                        "active" => p.ok,
                        "needs_attention" => p.err,
                        _ => p.ink_muted,
                    };
                    let time_txt = inst["trigger"]["next_due_epoch"]
                        .as_u64()
                        .map(|e| format!("下次 {}", format_epoch_short(e)))
                        .or_else(|| {
                            inst["trigger"]["last_run_at_epoch"]
                                .as_u64()
                                .map(|e| format!("最近 {}", format_epoch_short(e)))
                        })
                        .unwrap_or_else(|| if rounds == 0 { "尚未运行".into() } else { format!("共 {rounds} 轮") });
                    let foot_meta = match rate_pct {
                        Some(r) if rounds > 0 && rate_has_cancel_mismatch => {
                            format!("{rounds} 轮 · 近轮成功 {r}%（不含取消/中断） · {time_txt}")
                        }
                        Some(r) if rounds > 0 => format!("{rounds} 轮 · 成功率 {r}% · {time_txt}"),
                        _ if rounds == 0 => format!("尚未运行 · {time_txt}"),
                        _ => format!("{rounds} 轮 · {time_txt}"),
                    };

                    let id_card = id.clone();
                    let id_open = id.clone();
                    let id_wake = id.clone();

                    div()
                        .id(SharedString::from(format!("room-card-{idx}")))
                        .w(px(408.))
                        .rounded(px(11.))
                        .bg(c(p.surface))
                        .border_1()
                        .border_color(c(if is_err_alert {
                            p.err_border
                        } else if has_alert {
                            p.warn_border
                        } else {
                            p.border
                        }))
                        .overflow_hidden()
                        .v_flex()
                        .child(
                            div()
                                .id(SharedString::from(format!("room-card-body-{idx}")))
                                .cursor_pointer()
                                .p(px(13.))
                                .flex_1()
                                .h_flex()
                                .items_start()
                                .gap(px(12.))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_instance_room(id_card.clone(), window, cx);
                                }))
                                .when_some(thumb_path, |d, tp| {
                                    let thumb = self.thumb_or_queue(&tp, 240, cx);
                                    d.child(
                                        div()
                                            .w(px(60.))
                                            .h(px(80.))
                                            .flex_shrink_0()
                                            .rounded(px(7.))
                                            .bg(c(p.gallery_frame))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .overflow_hidden()
                                            .when_some(thumb, |box_d, thumb_pb| {
                                                box_d.child(img(thumb_pb).w_full().h_full().object_fit(ObjectFit::Cover))
                                            }),
                                    )
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .v_flex()
                                        .gap(px(5.))
                                        .child(
                                            div()
                                                .h_flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(8.))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .overflow_hidden()
                                                        .h_flex()
                                                        .items_center()
                                                        .gap(px(6.))
                                                        .child(div().flex_shrink_0().child(status_dot(dot_color)))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .overflow_hidden()
                                                                .font_bold()
                                                                .text_sm()
                                                                .text_color(c(p.ink))
                                                                .child(name),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .h_flex()
                                                        .items_center()
                                                        .gap(px(4.))
                                                        .when(status == "needs_attention", |x| {
                                                            x.child(micro_badge(
                                                                "需关注",
                                                                if is_err_alert { p.err } else { p.warn },
                                                                if is_err_alert { p.err_soft } else { p.warn_soft },
                                                                if is_err_alert { p.err_border } else { p.warn_border },
                                                            ))
                                                        })
                                                        .child(micro_badge(
                                                            trigger_txt,
                                                            p.ink_secondary,
                                                            p.recess,
                                                            p.border,
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(c(p.ink_muted))
                                                .child(card_title),
                                        )
                                        .when(
                                            ttl_badge.is_some()
                                                || quota_badge.is_some()
                                                || wake_badge.is_some()
                                                || supply_badge.is_some(),
                                            |d| {
                                                d.child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap(px(4.))
                                                        .when_some(ttl_badge, |x, b| {
                                                            x.child(micro_badge(b, p.warn, p.warn_soft, p.warn_border))
                                                        })
                                                        .when_some(quota_badge, |x, b| {
                                                            x.child(micro_badge(b, p.accent, p.accent_soft, p.accent_border))
                                                        })
                                                        .when_some(wake_badge, |x, b| {
                                                            x.child(micro_badge(b, p.info, p.info_soft, p.border))
                                                        })
                                                        .when_some(supply_badge, |x, b| {
                                                            x.child(micro_badge(b, p.ok, p.ok_soft, p.ok_border))
                                                        }),
                                                )
                                            },
                                        )
                                        .when(!latest_headline.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(c(p.ink))
                                                    .child(latest_headline),
                                            )
                                        })
                                        .when(!latest_meta.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(c(p.ink_muted))
                                                    .child(latest_meta),
                                            )
                                        })
                                        .when(pending_props > 0, |d| {
                                            d.child(
                                                div()
                                                    .px(px(8.))
                                                    .py(px(4.))
                                                    .rounded(px(6.))
                                                    .bg(c(p.warn_soft))
                                                    .border_1()
                                                    .border_color(c(p.warn_border))
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(c(p.warn))
                                                    .child(format!("⚡ 管家有 {pending_props} 条待确认提案")),
                                            )
                                        })
                                        .when(is_info_notice, |d| {
                                            let (nbg, nbd, nfg) = if is_err_alert && !notice_is_success {
                                                (p.err_soft, p.err_border, p.err)
                                            } else if notice_is_success {
                                                (p.ok_soft, p.ok_border, p.ok)
                                            } else {
                                                (p.info_soft, p.border, p.info)
                                            };
                                            d.child(
                                                div()
                                                    .px(px(8.))
                                                    .py(px(4.))
                                                    .rounded(px(6.))
                                                    .bg(c(nbg))
                                                    .border_1()
                                                    .border_color(c(nbd))
                                                    .text_xs()
                                                    .text_color(c(nfg))
                                                    .child(notice),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .px(px(14.))
                                .py(px(8.))
                                .bg(c(p.page))
                                .border_t_1()
                                .border_color(c(p.border))
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_xs()
                                        .text_color(c(p.ink_muted))
                                        .child(foot_meta),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .h_flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("rc-wake-{idx}")))
                                                .cursor_pointer()
                                                .px(px(8.))
                                                .py(px(3.))
                                                .rounded(px(6.))
                                                .bg(c(p.surface))
                                                .border_1()
                                                .border_color(c(p.border))
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(c(p.ink_secondary))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.trigger_wake_now(id_wake.clone(), cx);
                                                }))
                                                .child(icon_label("play", 11.0, p.ink_secondary, "跑一轮", 4.0)),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("rc-open-{idx}")))
                                                .cursor_pointer()
                                                .px(px(9.))
                                                .py(px(3.))
                                                .rounded(px(6.))
                                                .bg(c(p.surface_soft))
                                                .border_1()
                                                .border_color(c(p.border))
                                                .h_flex()
                                                .items_center()
                                                .gap(px(3.))
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(c(p.ink_secondary))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.open_instance_room(id_open.clone(), window, cx);
                                                }))
                                                .child("进入")
                                                .child(lucide_icon("chevron-right", 12.0, p.ink_secondary)),
                                        ),
                                ),
                        )
                }),
            )
        };

        let rooms_section = div()
            .v_flex()
            .gap(px(12.))
            .child(rooms_head)
            .child(room_cards);

        // ===== 3. 区块 2：最新出炉成品（双图并排 + 成片标记 + 精准直达 last_succeeded_round.round_id） =====
        let mut deliv_rows: Vec<(Value, String, Vec<String>, bool, String, String)> = self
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
                let (imgs, has_vid, title, specs) =
                    extract_deliverable_info(outs, if rid.is_empty() { "最新成品" } else { &rid });
                Some((inst.clone(), rid, imgs, has_vid, title, specs))
            })
            .collect();
        deliv_rows.sort_by(|a, b| {
            let ta = a.0["last_succeeded_round"]["timestamp_epoch"].as_u64().unwrap_or(0);
            let tb = b.0["last_succeeded_round"]["timestamp_epoch"].as_u64().unwrap_or(0);
            tb.cmp(&ta)
        });

        let recent_section = if deliv_rows.is_empty() {
            None
        } else {
            let cnt = deliv_rows.len();
            Some(
                div()
                    .v_flex()
                    .gap(px(12.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().text_sm().font_bold().text_color(c(p.ink)).child("最新出炉成品"))
                            .child(
                                div()
                                    .px(px(7.))
                                    .py(px(1.))
                                    .rounded(px(99.))
                                    .bg(c(p.recess))
                                    .text_xs()
                                    .font_bold()
                                    .text_color(c(p.ink_muted))
                                    .child(format!("{cnt}")),
                            ),
                    )
                    .child(div().flex().flex_wrap().gap(px(14.)).children(
                        deliv_rows.into_iter().enumerate().map(|(di, (inst, rid, imgs, has_vid, title, specs))| {
                            let iid = inst["id"].as_str().unwrap_or("").to_owned();
                            let iid_btn = iid.clone();
                            let rid_card = if rid.is_empty() { None } else { Some(rid.clone()) };
                            let rid_btn = rid_card.clone();
                            let rname = inst["name"].as_str().unwrap_or("").to_owned();
                            let ts = inst["last_succeeded_round"]["timestamp_epoch"]
                                .as_u64()
                                .map(format_epoch_short)
                                .unwrap_or_default();
                            let dur = inst["last_succeeded_round"]["duration_ms"]
                                .as_u64()
                                .map(|ms| format!("制作耗时 {}", format_duration_ms(ms)))
                                .unwrap_or_else(|| "已完成".into());

                            div()
                                .id(SharedString::from(format!("deliv-card-{di}")))
                                .cursor_pointer()
                                .w(px(556.))
                                .min_h(px(150.))
                                .rounded(px(11.))
                                .bg(c(p.surface))
                                .border_1()
                                .border_color(c(p.border))
                                .overflow_hidden()
                                .h_flex()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_instance_room_at_round(iid.clone(), rid_card.clone(), window, cx);
                                }))
                                .when(!imgs.is_empty(), |d| {
                                    let is_pair = imgs.len() >= 2;
                                    let thumbs: Vec<Option<PathBuf>> = imgs
                                        .into_iter()
                                        .take(2)
                                        .map(|ip| self.thumb_or_queue(&ip, 420, cx))
                                        .collect();
                                    d.child(
                                        div()
                                            .w(px(if is_pair { 206. } else { 172. }))
                                            .h(px(150.))
                                            .flex_shrink_0()
                                            .bg(c(p.gallery_frame))
                                            .h_flex()
                                            .gap(px(2.))
                                            .overflow_hidden()
                                            .children(thumbs.into_iter().map(|thumb| {
                                                div()
                                                    .flex_1()
                                                    .h_full()
                                                    .overflow_hidden()
                                                    .when_some(thumb, |box_d, thumb_pb| {
                                                        box_d.child(img(thumb_pb).w_full().h_full().object_fit(ObjectFit::Cover))
                                                    })
                                            })),
                                    )
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .p(px(14.))
                                        .v_flex()
                                        .justify_between()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .v_flex()
                                                .gap(px(5.))
                                                .child(
                                                    div()
                                                        .h_flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(8.))
                                                        .text_xs()
                                                        .text_color(c(p.ink_muted))
                                                        .child(div().min_w_0().overflow_hidden().child(rname))
                                                        .child(ts),
                                                )
                                                .child(
                                                    div()
                                                        .h_flex()
                                                        .items_center()
                                                        .gap(px(6.))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .text_sm()
                                                                .font_bold()
                                                                .text_color(c(p.ink))
                                                                .child(title),
                                                        )
                                                        .when(has_vid, |x| {
                                                            x.child(micro_badge("▶ 成片", p.accent, p.accent_soft, p.accent_border))
                                                        }),
                                                )
                                                .when(!specs.is_empty(), |d| {
                                                    d.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(c(p.ink_secondary))
                                                            .child(specs),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .h_flex()
                                                .items_center()
                                                .justify_between()
                                                .child(div().text_xs().text_color(c(p.ink_muted)).child(dur))
                                                .child(
                                                    Button::new(SharedString::from(format!("deliv-go-{di}")))
                                                        .xsmall()
                                                        .primary()
                                                        .label(if has_vid { "播放成片 →" } else { "查看成品 →" })
                                                        .on_click(cx.listener(move |this, _, window, cx| {
                                                            this.open_instance_room_at_round(
                                                                iid_btn.clone(),
                                                                rid_btn.clone(),
                                                                window,
                                                                cx,
                                                            );
                                                        })),
                                                ),
                                        ),
                                )
                        }),
                    )),
            )
        };

        // ===== 4. 区块 3：卡带库（含外挂素材仓计数） =====
        let templates_section = div()
            .v_flex()
            .gap(px(12.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_sm().font_bold().text_color(c(p.ink)).child("卡带库"))
                    .child(
                        div()
                            .px(px(7.))
                            .py(px(1.))
                            .rounded(px(99.))
                            .bg(c(p.recess))
                            .text_xs()
                            .font_bold()
                            .text_color(c(p.ink_muted))
                            .child(format!("{}", self.catalog_cards.len())),
                    )
                    .child(div().text_xs().text_color(c(p.ink_muted)).child("选一张卡带直接建新房间")),
            )
            .child(div().flex().flex_wrap().gap(px(10.)).children(
                self.catalog_cards.iter().enumerate().map(|(cidx, card)| {
                    let cid = card["id"].as_str().unwrap_or("").to_owned();
                    let title = card["title"].as_str().unwrap_or(&cid).to_owned();
                    let summary = card["summary"].as_str().unwrap_or("").to_owned();
                    let in_cnt = card["inputs"].as_array().map(|a| a.len()).unwrap_or(0);
                    let out_cnt = card["outputs"].as_array().map(|a| a.len()).unwrap_or(0);
                    let presets_cnt = card["presets"].as_array().map(|a| a.len()).unwrap_or(0);
                    let vaults_cnt = card["attached_vaults"].as_array().map(|a| a.len()).unwrap_or(0);
                    let badge_txt = if presets_cnt > 0 {
                        format!("{presets_cnt} 预设")
                    } else {
                        format!("{in_cnt} 参数")
                    };
                    let foot_meta = if vaults_cnt > 0 {
                        format!("{in_cnt} 入参 · {out_cnt} 产出 · {vaults_cnt} 个素材仓")
                    } else {
                        format!("{in_cnt} 入参 · {out_cnt} 产出")
                    };

                    div()
                        .id(SharedString::from(format!("tpl-new-{cidx}")))
                        .cursor_pointer()
                        .w(px(292.))
                        .p(px(13.))
                        .rounded(px(10.))
                        .bg(c(p.surface))
                        .border_1()
                        .border_color(c(p.border))
                        .v_flex()
                        .justify_between()
                        .gap(px(8.))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.create_card_idx = cidx;
                            this.active_modal = RuntimeModal::CreateInstance;
                            this.rebuild_create_dynamic_inputs(window, cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .v_flex()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .h_flex()
                                        .items_start()
                                        .justify_between()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .font_bold()
                                                .text_xs()
                                                .text_color(c(p.ink))
                                                .child(title),
                                        )
                                        .child(micro_badge(badge_txt, p.ink_secondary, p.recess, p.border)),
                                )
                                .when(!summary.is_empty(), |d| {
                                    let short_sum: String = summary.chars().take(54).collect();
                                    d.child(div().text_xs().text_color(c(p.ink_muted)).child(short_sum))
                                }),
                        )
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(div().text_color(c(p.ink_muted)).child(foot_meta))
                                .child(div().font_semibold().text_color(c(p.accent)).child("建房间 →")),
                        )
                }),
            ));

        let ops_strip = self.render_ops_fuel_and_release_strip(cx);

        let main_scroll = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(c(p.page))
            .px(px(26.))
            .py(px(20.))
            .v_flex()
            .gap(px(22.))
            .child(ops_strip)
            .child(rooms_section)
            .when_some(recent_section, |d, sec| d.child(sec))
            .child(templates_section)
            .overflow_y_scrollbar();

        let mut content_row = div().flex_1().min_h_0().h_flex();
        if self.prefs.runtime_fleet_open {
            content_row = content_row.child(self.render_fleet_drawer(cx));
        }
        content_row = content_row.child(main_scroll);

        div()
            .size_full()
            .bg(c(p.page))
            .v_flex()
            .child(topbar)
            .child(content_row)
    }

    fn render_fleet_drawer(&self, cx: &mut Context<Self>) -> Div {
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
        let eng_lbl = self.steward_engine_label();
        let total_rooms = self.instances.len();
        let active_rooms = self
            .instances
            .iter()
            .filter(|i| i["status"].as_str() == Some("active"))
            .count();
        let is_confirm_all = self.confirm_policy == "confirm_all";
        let drawer_w = self.prefs.runtime_fleet_width.clamp(300.0, 560.0);

        // 动态快捷提示芯片（基于真实卡带和房间状态）
        let mut quick_chips: Vec<String> = vec!["巡检全部房间".into(), "查最近异常".into(), "汇报各房最新产出".into()];
        if let Some(first_card) = self.catalog_cards.first().and_then(|c| c["title"].as_str()) {
            let short: String = first_card.chars().take(10).collect();
            quick_chips.push(format!("建「{short}」定时房"));
        }

        div()
            .w(px(drawer_w))
            .h_full()
            .overflow_hidden()
            .bg(c(p.rail))
            .border_r_1()
            .border_color(c(p.border))
            .v_flex()
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(8.))
                    .bg(c(p.surface))
                    .border_b_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(6.))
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
                                    .child(
                                        div()
                                            .w(px(24.))
                                            .h(px(24.))
                                            .rounded(px(7.))
                                            .bg(c(p.accent))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(lucide_icon("bot", 14.0, 0xFFFFFF)),
                                    )
                                    .child(
                                        div()
                                            .v_flex()
                                            .child(div().font_bold().text_xs().text_color(c(p.ink)).child("全局总控 AI"))
                                            .child(div().text_xs().text_color(c(p.ink_muted)).child(eng_lbl)),
                                    ),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(3.))
                                    .child(
                                        Button::new("fleet-narrow")
                                            .xsmall()
                                            .ghost()
                                            .label("‹")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.prefs.runtime_fleet_width = (this.prefs.runtime_fleet_width - 36.0).max(300.0);
                                                this.save_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("fleet-wide")
                                            .xsmall()
                                            .ghost()
                                            .label("›")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.prefs.runtime_fleet_width = (this.prefs.runtime_fleet_width + 36.0).min(560.0);
                                                this.save_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("fleet-eng-btn")
                                            .xsmall()
                                            .ghost()
                                            .label("引擎")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.open_steward_engine_modal(window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("fleet-close-btn")
                                            .xsmall()
                                            .ghost()
                                            .label("收起")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.prefs.runtime_fleet_open = false;
                                                this.save_prefs();
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("执行确认策略"))
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .id("fl-pol-hr")
                                            .cursor_pointer()
                                            .px(px(7.))
                                            .py(px(2.))
                                            .rounded(px(5.))
                                            .bg(c(if !is_confirm_all { p.accent_soft } else { p.recess }))
                                            .border_1()
                                            .border_color(c(if !is_confirm_all { p.accent_border } else { p.border }))
                                            .text_xs()
                                            .text_color(c(if !is_confirm_all { p.accent } else { p.ink_muted }))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_confirm_policy("confirm_high_risk", cx);
                                            }))
                                            .child("高危确认"),
                                    )
                                    .child(
                                        div()
                                            .id("fl-pol-all")
                                            .cursor_pointer()
                                            .px(px(7.))
                                            .py(px(2.))
                                            .rounded(px(5.))
                                            .bg(c(if is_confirm_all { p.warn_soft } else { p.recess }))
                                            .border_1()
                                            .border_color(c(if is_confirm_all { p.warn_border } else { p.border }))
                                            .text_xs()
                                            .text_color(c(if is_confirm_all { p.warn } else { p.ink_muted }))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_confirm_policy("confirm_all", cx);
                                            }))
                                            .child("全量确认"),
                                    ),
                            ),
                    ),
            )
            .when(!proposals.is_empty(), |d| {
                d.child(div().p(px(10.)).v_flex().gap(px(6.)).children(
                    proposals.into_iter().enumerate().map(|(i, pr)| {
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
                            .unwrap_or("总控 AI 提案")
                            .to_owned();
                        let detail_txt = pr["summary"]
                            .as_str()
                            .or_else(|| pr["risk_note"].as_str())
                            .unwrap_or("")
                            .to_owned();
                        let risk = pr["risk_level"].as_str().unwrap_or("").to_owned();
                        let diff_lines: Vec<String> = pr["diff_lines"]
                            .as_array()
                            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                            .unwrap_or_default();
                        div()
                            .p(px(10.))
                            .rounded(px(9.))
                            .bg(c(p.warn_soft))
                            .border_1()
                            .border_color(c(p.warn_border))
                            .v_flex()
                            .gap(px(6.))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.))
                                    .child(div().text_xs().font_semibold().text_color(c(p.warn)).child(title))
                                    .when(!risk.is_empty(), |x| {
                                        x.child(micro_badge(risk, p.err, p.err_soft, p.err_border))
                                    }),
                            )
                            .when(!detail_txt.is_empty(), |x| {
                                x.child(div().text_xs().text_color(c(p.ink_secondary)).child(detail_txt))
                            })
                            .when(!diff_lines.is_empty(), |x| {
                                x.child(
                                    div()
                                        .p(px(6.))
                                        .rounded(px(6.))
                                        .bg(c(p.surface))
                                        .v_flex()
                                        .gap(px(2.))
                                        .children(diff_lines.into_iter().map(|dl| {
                                            div().text_xs().text_color(c(p.ink_secondary)).child(format!("• {dl}"))
                                        })),
                                )
                            })
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(6.))
                                    .child(
                                        Button::new(SharedString::from(format!("fp-ok-{i}")))
                                            .xsmall()
                                            .primary()
                                            .label("确认执行")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.decide_proposal("fleet", pid_a.clone(), "confirm", cx);
                                            })),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("fp-no-{i}")))
                                            .xsmall()
                                            .ghost()
                                            .label("拒绝")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.decide_proposal("fleet", pid_r.clone(), "reject", cx);
                                            })),
                                    ),
                            )
                    }),
                ))
            })
            .child(
                div()
                    .id("fleet-chat-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(12.))
                    .v_flex()
                    .gap(px(8.))
                    .track_scroll(&self.fleet_scroll)
                    .vertical_scrollbar(&self.fleet_scroll)
                    .when(msgs.is_empty(), |d| {
                        d.child(
                            div()
                                .p(px(12.))
                                .rounded(px(10.))
                                .bg(c(p.surface))
                                .border_1()
                                .border_color(c(p.border))
                                .v_flex()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .h_flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().font_bold().text_color(c(p.ink)).child("全局总控已就绪"))
                                        .child(micro_badge(
                                            format!("{active_rooms}/{total_rooms} 房在岗"),
                                            p.ok,
                                            p.ok_soft,
                                            p.ok_border,
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c(p.ink_secondary))
                                        .child("已实时接入全部产线房间状态、共享余粮与排程策略。支持鼠标划选任意回复文字复制。"),
                                ),
                        )
                    })
                    .children(msgs.into_iter().enumerate().map(|(mi, m)| {
                        let role = m["role"].as_str().unwrap_or("assistant");
                        let raw_text = m["text"]
                            .as_str()
                            .or_else(|| m["content"].as_str())
                            .unwrap_or("");
                        let text = unwrap_steward_message(raw_text);
                        let ts = m["timestamp_epoch"]
                            .as_u64()
                            .map(format_epoch_short)
                            .unwrap_or_default();
                        let act = m["executed_action"].as_str().unwrap_or("").to_owned();
                        let kind = m["kind"].as_str().unwrap_or("");
                        let diag = m["diagnosis"].as_str().unwrap_or("").to_owned();
                        let denied = m["boundary_denied"].as_bool().unwrap_or(false);
                        let is_user = role == "user";
                        let sender_lbl = if is_user {
                            "你"
                        } else if kind == "briefing" {
                            "看门狗简报"
                        } else if kind == "reflection" {
                            "周期复盘"
                        } else {
                            "总控 AI"
                        };
                        div()
                            .p(px(10.))
                            .rounded(px(10.))
                            .bg(c(if is_user {
                                p.accent_soft
                            } else if denied {
                                p.err_soft
                            } else {
                                p.surface
                            }))
                            .border_1()
                            .border_color(c(if is_user {
                                p.accent_border
                            } else if denied {
                                p.err_border
                            } else {
                                p.border
                            }))
                            .v_flex()
                            .gap(px(5.))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(c(if is_user { p.accent } else if denied { p.err } else { p.ink_secondary }))
                                            .child(sender_lbl),
                                    )
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child(ts)),
                            )
                            .child(selectable_markdown(SharedString::from(format!("fl-md-{mi}")), text))
                            .when(!diag.is_empty(), |x| {
                                x.child(
                                    div()
                                        .p(px(7.))
                                        .rounded(px(6.))
                                        .bg(c(p.info_soft))
                                        .text_xs()
                                        .text_color(c(p.info))
                                        .child(format!("诊断结论：{diag}")),
                                )
                            })
                            .when(!is_user && !act.is_empty(), |x| {
                                x.child(div().text_xs().text_color(c(p.ink_muted)).child(format!("动作：{act}")))
                            })
                    }))
                    .when_some(self.busy_label.clone(), |d, lbl| {
                        d.child(
                            div()
                                .p(px(9.))
                                .rounded(px(8.))
                                .bg(c(p.accent_soft))
                                .border_1()
                                .border_color(c(p.accent_border))
                                .text_xs()
                                .font_semibold()
                                .text_color(c(p.accent))
                                .child(format!("⏳ {lbl}")),
                        )
                    }),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .p(px(10.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(7.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(5.))
                            .children(quick_chips.into_iter().enumerate().map(|(ci, chip)| {
                                let chip_send = chip.clone();
                                div()
                                    .id(SharedString::from(format!("fchip-{ci}")))
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(3.))
                                    .rounded(px(99.))
                                    .bg(c(p.surface))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(p.ink_secondary))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.send_fleet_message(Some(chip_send.clone()), window, cx);
                                    }))
                                    .child(chip)
                            })),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap(px(6.))
                            .child(div().flex_1().child(Input::new(&self.fleet_chat_input).small()))
                            .child(
                                Button::new("fleet-send")
                                    .small()
                                    .primary()
                                    .label("发送")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.send_fleet_message(None, window, cx);
                                    })),
                            ),
                    ),
            )
    }
}
