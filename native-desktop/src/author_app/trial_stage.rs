//! 作者设计台底部「本步结果 / 本步设置 / 运行记录」工作区：
//! - 100% 人类可读结果舞台（自动追踪关联缓存/文稿文件，展示真实爆款作品卡片、实拍画面或排版文稿；彻底清除原始 JSON 与英文 `data_trace`）
//! - 支持一键「放大看结果 / 恢复分栏」，告别挤在底部窄框里看结果
//! - 「人工接力」仅在后端确实存在待人工交付条目时才显现，平时零干扰
//! - 「本步设置」彻底贯彻 AI-First 零手输参数哲学：下拉选项点选即换，其余设置清晰解读 + 一键「让 AI 帮我改这项」

use crate::author_app::AuthorDeskApp;
use crate::author_app::state::*;
use crate::contract::parse_keyword_tags;
use crate::human_view::{extract_human_trial_result, human_scalar_value};
use crate::runtime_app::state::{format_duration_ms, open_file_in_os};
use crate::theme::c;
use crate::ui_kit::{btn_mono, btn_outline, btn_run, dot, kbd_chip, left_bar, toggle_pill};
use crate::widgets::{icon_label, lucide_icon, selectable_markdown};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::StyledExt;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, Context, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ObjectFit, ParentElement, Pixels, SharedString, StatefulInteractiveElement,
    Styled, StyledImage as _, div, img, px, rgba,
};
use serde_json::{Value, json};
use std::path::PathBuf;

/// 将 `trial-0017` 翻译为自然中文「第 17 次运行」，避免暴露英文编号。
fn human_trial_label(tid: &str) -> String {
    let trimmed = tid.trim();
    if trimmed.is_empty() {
        return "暂无运行记录".into();
    }
    if let Some(num) = trimmed
        .strip_prefix("trial-")
        .and_then(|s| s.parse::<u32>().ok())
    {
        return format!("第 {num} 次运行");
    }
    format!("运行记录 {trimmed}")
}

impl AuthorDeskApp {
    /// 渲染底部「本步结果 / 本步设置 / 运行记录」面板（支持一键放大为宽敞阅读视图）。
    pub fn render_github_bottom_dock(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let node = self.metro_nodes.get(self.selected_step_idx).cloned();
        let step_no = format!("{:02}", self.selected_step_idx + 1);
        let step_label = node
            .as_ref()
            .map(|n| n.label.clone())
            .unwrap_or_else(|| "当前步骤".into());
        let (visuals, _) = self
            .selected_trial
            .as_ref()
            .map(extract_trial_visuals)
            .unwrap_or_else(|| (Vec::new(), String::new()));
        let trial_dur = self
            .selected_trial
            .as_ref()
            .and_then(|t| t["elapsed_ms"].as_u64().or_else(|| t["duration_ms"].as_u64()))
            .map(format_duration_ms)
            .unwrap_or_default();
        let is_locked = self
            .selected_trial
            .as_ref()
            .and_then(|t| t["is_locked"].as_bool())
            .unwrap_or(false);
        let status_line = if self.trial_running {
            "正在运行中…".to_owned()
        } else if self.selected_trial.is_some() {
            if visuals.is_empty() {
                format!(
                    "{}已完成 · {}",
                    if is_locked { "已锁定满意样本 · " } else { "" },
                    if trial_dur.is_empty() { "可查结果" } else { &trial_dur }
                )
            } else {
                format!(
                    "{}{} 张成品画面 · {}",
                    if is_locked { "已锁定满意样本 · " } else { "" },
                    visuals.len(),
                    if trial_dur.is_empty() { "已完成" } else { &trial_dur }
                )
            }
        } else {
            "尚未试跑".to_owned()
        };
        let log_cnt = self.logs.len();

        // 42px 清爽中文 Dock 顶栏
        let bd_head = div()
            .h(px(42.))
            .flex_shrink_0()
            .pl(px(16.))
            .pr(px(10.))
            .bg(c(p.rail))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .min_w_0()
                    .h_full()
                    .h_flex()
                    .items_center()
                    .gap(px(18.))
                    .child(
                        div()
                            .min_w_0()
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(12.))
                                    .text_color(c(p.ink_muted))
                                    .child(step_no.clone()),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(13.5))
                                    .font_bold()
                                    .text_color(c(p.ink))
                                    .child(step_label),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(c(if is_locked { p.ok } else { p.ink_muted }))
                                    .child(status_line),
                            ),
                    )
                    .child(
                        div()
                            .h_full()
                            .h_flex()
                            .items_stretch()
                            .gap(px(18.))
                            .children(
                                [
                                    (AuthorDockTab::Trial, "本步结果", 0usize),
                                    (AuthorDockTab::Slots, "本步设置", 0usize),
                                    (AuthorDockTab::Logs, "运行记录", log_cnt),
                                ]
                                .into_iter()
                                .map(|(tab, lbl, cnt)| {
                                    let act = self.dock_tab == tab;
                                    div()
                                        .id(SharedString::from(format!("bd-tab-{lbl}")))
                                        .relative()
                                        .h_full()
                                        .cursor_pointer()
                                        .h_flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .text_size(px(12.5))
                                        .font_semibold()
                                        .text_color(c(if act { p.ink } else { p.ink_muted }))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.dock_tab = tab;
                                            this.prefs.author_logs_collapsed = false;
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                        .when(cnt > 0, |d| {
                                            d.child(
                                                div()
                                                    .px(px(5.))
                                                    .py(px(0.5))
                                                    .rounded_full()
                                                    .bg(c(p.recess))
                                                    .text_size(px(10.5))
                                                    .text_color(c(p.ink_muted))
                                                    .child(cnt.to_string()),
                                            )
                                        })
                                        .when(act, |d| {
                                            d.child(
                                                div()
                                                    .absolute()
                                                    .left(px(0.))
                                                    .right(px(0.))
                                                    .bottom(px(0.))
                                                    .h(px(1.5))
                                                    .rounded_full()
                                                    .bg(c(p.ink)),
                                            )
                                        })
                                }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .h_flex()
                    .items_center()
                    .gap(px(4.))
                    // 放大看结果 / 恢复分栏 —— 无框极简幽灵样式（对齐设计图顶栏克制感）
                    .child(
                        div()
                            .id("bd-expand-large")
                            .cursor_pointer()
                            .h(px(26.))
                            .px(px(8.))
                            .rounded(px(6.))
                            .when(self.dock_expanded_large, |d| d.bg(c(p.surface_soft)))
                            .h_flex()
                            .items_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dock_expanded_large = !this.dock_expanded_large;
                                if this.dock_expanded_large {
                                    this.prefs.author_logs_collapsed = false;
                                }
                                cx.notify();
                            }))
                            .child(icon_label(
                                if self.dock_expanded_large {
                                    "chevron-down"
                                } else {
                                    "maximize-2"
                                },
                                12.5,
                                if self.dock_expanded_large {
                                    p.ink
                                } else {
                                    p.ink_secondary
                                },
                                if self.dock_expanded_large {
                                    "恢复分栏"
                                } else {
                                    "放大看结果"
                                },
                                4.5,
                            )),
                    )
                    .child(
                        div()
                            .id("bd-run-down")
                            .cursor_pointer()
                            .h(px(28.))
                            .px(px(9.))
                            .rounded(px(6.))
                            .h_flex()
                            .items_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dock_tab = AuthorDockTab::Trial;
                                this.prefs.author_logs_collapsed = false;
                                this.run_step_trial(true, cx);
                            }))
                            .child(icon_label("skip-forward", 13.0, p.ink_secondary, "跑到终点", 4.5)),
                    )
                    .when(!self.dock_expanded_large, |d| {
                        d.child(
                            div()
                                .id("bd-fold-btn")
                                .cursor_pointer()
                                .w(px(26.))
                                .h(px(26.))
                                .rounded(px(6.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.prefs.author_logs_collapsed = !this.prefs.author_logs_collapsed;
                                    this.save_prefs();
                                    cx.notify();
                                }))
                                .child(lucide_icon(
                                    if self.prefs.author_logs_collapsed {
                                        "chevron-up"
                                    } else {
                                        "chevron-down"
                                    },
                                    14.0,
                                    p.ink_secondary,
                                )),
                        )
                    })
                    .child(
                        div()
                            .id("bd-run-step")
                            .ml(px(4.))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dock_tab = AuthorDockTab::Trial;
                                this.prefs.author_logs_collapsed = false;
                                this.run_step_trial(false, cx);
                            }))
                            .child(
                                btn_run(
                                    Some(if self.trial_running { "loader-circle" } else { "play" }),
                                    if self.trial_running { "运行中…" } else { "试跑本步" },
                                    p,
                                )
                                .h(px(28.))
                                .px(px(13.))
                                .text_size(px(12.)),
                            ),
                    ),
            );

        let mut dock = div()
            .bg(c(p.rail))
            .border_t_1()
            .border_color(c(p.border))
            .v_flex()
            .child(bd_head);

        if self.dock_expanded_large && !self.prefs.author_logs_collapsed {
            dock = dock.flex_1().min_h_0();
        } else {
            dock = dock.flex_shrink_0();
        }

        if !self.prefs.author_logs_collapsed {
            let body = match self.dock_tab {
                AuthorDockTab::Trial => self.render_dock_trial_body(&visuals, cx),
                AuthorDockTab::Slots => self.render_dock_slots_body(node.as_ref(), cx),
                AuthorDockTab::Logs => self.render_dock_logs_body(cx),
            };
            if self.dock_expanded_large {
                dock = dock.child(div().flex_1().min_h_0().v_flex().child(body));
            } else {
                let dock_h = self.prefs.author_dock_height.clamp(250.0, 560.0);
                dock = dock.child(div().h(px(dock_h)).v_flex().child(body));
            }
        }

        dock
    }

    /// 渲染「本步结果」：左宽敞人类可读结果舞台 + 右 340px「本步验收与改动」（彻底消除 raw JSON 与 `data_trace`）。
    fn render_dock_trial_body(
        &self,
        visuals: &[(String, String)],
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let node = self.metro_nodes.get(self.selected_step_idx);
        let cur_step_id = node.map(|n| n.id.as_str()).unwrap_or("");
        let step_label = node.map(|n| n.label.clone()).unwrap_or_else(|| "当前步骤".into());
        let step_no = format!("{:02}", self.selected_step_idx + 1);
        let input_meta = self
            .xray_json
            .as_ref()
            .and_then(|x| x["input_meta"].as_object());

        let active_img = visuals
            .get(self.selected_visual_idx)
            .or_else(|| visuals.first());
        let cur_tid = self
            .selected_trial
            .as_ref()
            .and_then(|t| t["trial_id"].as_str().or_else(|| t["id"].as_str()))
            .unwrap_or("")
            .to_owned();
        let cmp_tid = self
            .compare_trial
            .as_ref()
            .and_then(|t| t["trial_id"].as_str().or_else(|| t["id"].as_str()))
            .unwrap_or("")
            .to_owned();
        let is_locked = self
            .selected_trial
            .as_ref()
            .and_then(|t| t["is_locked"].as_bool())
            .unwrap_or(false);

        let step_trials: Vec<Value> = self
            .recent_trials
            .iter()
            .filter(|t| t["step_id"].as_str() == Some(cur_step_id))
            .take(8)
            .cloned()
            .collect();

        let (cmp_visuals, _) = self
            .compare_trial
            .as_ref()
            .map(extract_trial_visuals)
            .unwrap_or_else(|| (Vec::new(), String::new()));
        let has_compare_pair =
            (!cmp_visuals.is_empty() && !visuals.is_empty()) || visuals.len() >= 2;
        let is_image = !visuals.is_empty();

        // 提取 100% 人类可读结果（含磁盘缓存作品清单与关联 Markdown 文稿）
        let human_res = self
            .selected_trial
            .as_ref()
            .map(|tr| extract_human_trial_result(tr, visuals.len(), input_meta));
        let av_media = self
            .selected_trial
            .as_ref()
            .map(extract_trial_av_media)
            .unwrap_or_default();

        // 仅当后端实际存在待人工接力的条目时才展示「人工接力」开关
        let has_active_relay = self
            .relay_state
            .as_ref()
            .and_then(|r| r["items"].as_object())
            .is_some_and(|m| !m.is_empty());

        let has_items = human_res.as_ref().is_some_and(|h| !h.items.is_empty());
        let has_docs = human_res.as_ref().is_some_and(|h| !h.docs.is_empty());

        // 确定左舞台当前显示哪种人类视图（0=首选主结果，1=作品明细，2=完整文稿）
        let view_tab = self.trial_result_view_tab;

        // ===== 左侧工具栏（零 JSON 按钮、零多余人工接力按钮、纯中文清晰切换） =====
        let left_toolbar = div()
            .relative()
            .h(px(40.))
            .flex_shrink_0()
            .px(px(16.))
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .when(is_image, |d| {
                        d.child(
                            div()
                                .h(px(26.))
                                .p(px(2.))
                                .rounded(px(6.))
                                .bg(c(p.recess))
                                .border_1()
                                .border_color(c(p.border))
                                .h_flex()
                                .items_center()
                                .gap(px(2.))
                                .child(self.seg_mode_btn("pm-single", PreviewMode::Single, "成品画面", cx))
                                .when(has_compare_pair, |s| {
                                    s.child(self.seg_mode_btn("pm-sbs", PreviewMode::SideBySide, "并排对比", cx))
                                        .child(self.seg_mode_btn("pm-onion", PreviewMode::OnionSkin, "叠图对比", cx))
                                }),
                        )
                        .when_some(active_img.cloned(), |x, (lbl, path)| {
                            x.child(
                                div()
                                    .id("stage-fullscreen-img")
                                    .cursor_pointer()
                                    .h(px(24.))
                                    .px(px(8.))
                                    .rounded(px(5.))
                                    .h_flex()
                                    .items_center()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.active_modal = AuthorModal::ImageFullscreen {
                                            title: lbl.clone(),
                                            path: path.clone(),
                                        };
                                        cx.notify();
                                    }))
                                    .child(icon_label("maximize", 11.5, p.ink_secondary, "全屏看图", 4.0)),
                            )
                        })
                        .when(self.preview_mode == PreviewMode::OnionSkin && has_compare_pair, |x| {
                            x.child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(3.))
                                    .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child("透明度"))
                                    .children([(0.25_f32, "25%"), (0.5, "50%"), (0.75, "75%")].into_iter().map(|(v, lbl)| {
                                        let act = (self.onion_opacity - v).abs() < 0.05;
                                        div()
                                            .id(SharedString::from(format!("onion-{lbl}")))
                                            .cursor_pointer()
                                            .px(px(6.))
                                            .py(px(2.))
                                            .rounded(px(4.))
                                            .bg(c(if act { p.surface_soft } else { p.rail }))
                                            .text_size(px(11.))
                                            .text_color(c(if act { p.ink } else { p.ink_muted }))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.onion_opacity = v;
                                                cx.notify();
                                            }))
                                            .child(lbl)
                                    })),
                            )
                        })
                    })
                    .when(has_items && has_docs, |d| {
                        d.child(
                            div()
                                .h(px(26.))
                                .p(px(2.))
                                .rounded(px(6.))
                                .bg(c(p.recess))
                                .border_1()
                                .border_color(c(p.border))
                                .h_flex()
                                .items_center()
                                .gap(px(2.))
                                .children([(0usize, "结果清单"), (2usize, "完整文稿")].into_iter().map(|(ti, lbl)| {
                                    let act = view_tab == ti;
                                    div()
                                        .id(SharedString::from(format!("tr-vtab-{ti}")))
                                        .cursor_pointer()
                                        .h(px(20.))
                                        .px(px(9.))
                                        .rounded(px(4.))
                                        .bg(c(if act { p.surface } else { p.recess }))
                                        .h_flex()
                                        .items_center()
                                        .text_size(px(11.5))
                                        .font_medium()
                                        .text_color(c(if act { p.ink } else { p.ink_muted }))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.trial_result_view_tab = ti;
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                })),
                        )
                    })
                    .when(!is_image && !(has_items && has_docs), |d| {
                        let title_txt = human_res
                            .as_ref()
                            .filter(|h| !h.items_title.is_empty())
                            .map(|h| h.items_title.clone())
                            .unwrap_or_else(|| format!("「{step_label}」产出结果"));
                        d.child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap(px(6.))
                                .text_size(px(12.5))
                                .font_semibold()
                                .text_color(c(p.ink))
                                .child(lucide_icon("sparkles", 13.0, p.accent))
                                .child(title_txt),
                        )
                    })
                    .when(has_active_relay || self.preview_mode == PreviewMode::HumanRelay, |d| {
                        d.child(
                            div()
                                .id("pm-relay")
                                .cursor_pointer()
                                .h(px(24.))
                                .px(px(8.))
                                .rounded(px(5.))
                                .bg(c(if self.preview_mode == PreviewMode::HumanRelay {
                                    p.warn_soft
                                } else {
                                    p.surface
                                }))
                                .border_1()
                                .border_color(c(p.warn_border))
                                .h_flex()
                                .items_center()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.preview_mode == PreviewMode::HumanRelay {
                                        this.preview_mode = PreviewMode::Single;
                                    } else {
                                        this.load_human_relay_state(cx);
                                        this.preview_mode = PreviewMode::HumanRelay;
                                    }
                                    cx.notify();
                                }))
                                .child(icon_label("hand", 11.5, p.warn, "待你交付素材", 4.0)),
                        )
                    }),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(6.))
                    .when(!step_trials.is_empty(), |d| {
                        let cur_label = if cur_tid.is_empty() {
                            format!("{} 次历史运行", step_trials.len())
                        } else {
                            human_trial_label(&cur_tid)
                        };
                        d.child(
                            div()
                                .id("trial-hist-trigger")
                                .cursor_pointer()
                                .h(px(26.))
                                .px(px(9.))
                                .rounded(px(6.))
                                .bg(c(if self.trial_history_menu_open {
                                    p.surface_soft
                                } else {
                                    p.surface
                                }))
                                .border_1()
                                .border_color(c(p.border))
                                .h_flex()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(12.))
                                .text_color(c(p.ink_secondary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.trial_history_menu_open = !this.trial_history_menu_open;
                                    cx.notify();
                                }))
                                .child(lucide_icon("rotate-ccw", 11.5, p.ink_muted))
                                .child(cur_label)
                                .child(lucide_icon("chevron-down", 11.5, p.ink_muted)),
                        )
                    }),
            );

        // ===== 左侧主结果展示舞台（100% 人类可读） =====
        let stage_inner: AnyElement = if self.trial_running {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .font_medium()
                        .text_color(c(p.ink))
                        .child(lucide_icon("loader-circle", 15.0, p.accent))
                        .child(format!("正在运行「{step_label}」，请稍候…")),
                )
                .child(
                    div()
                        .w(px(240.))
                        .h(px(3.))
                        .rounded_full()
                        .bg(c(p.border))
                        .child(div().w(px(130.)).h_full().rounded_full().bg(c(p.accent))),
                )
                .into_any_element()
        } else if self.preview_mode == PreviewMode::HumanRelay {
            self.render_human_relay_view(cx)
        } else if self.selected_trial.is_none() {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .child(lucide_icon("play", 20.0, p.accent))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_semibold()
                        .text_color(c(p.ink))
                        .child(format!("「{step_label}」还没有试跑结果")),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(c(p.ink_muted))
                        .child("点击下方「试跑本步」，立即在这里直观查看成品结果并随时让 AI 调整"),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .h_flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("empty-trial-run")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.run_step_trial(false, cx)))
                                .child(
                                    btn_run(Some("play"), "试跑本步", p)
                                        .h(px(30.))
                                        .px(px(14.))
                                        .text_size(px(12.5)),
                                ),
                        )
                        .child(kbd_chip("Ctrl ↵", p)),
                )
                .into_any_element()
        } else if !is_image || (view_tab == 2 && has_docs) {
            let hr = human_res.clone().unwrap();
            let err_prompt = format!(
                "步骤「{step_label}」运行遇到问题，请用白话告诉我原因并帮我修复：{}",
                hr.error_plain
            );
            let step_lbl_for_cards = step_label.clone();
            let step_id_for_cards = cur_step_id.to_owned();

            div()
                .size_full()
                .overflow_hidden()
                .child(
                    div()
                        .size_full()
                        .p(px(14.))
                        .v_flex()
                        .gap(px(12.))
                        // 1. 异常告警卡（若有失败）
                        .when(!hr.ok, |d| {
                            let ep = err_prompt.clone();
                            let sl = step_label.clone();
                            let sid = cur_step_id.to_owned();
                            d.child(
                                div()
                                    .p(px(12.))
                                    .rounded(px(9.))
                                    .bg(c(p.err_soft))
                                    .border_1()
                                    .border_color(c(p.err_border))
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .v_flex()
                                            .gap(px(3.))
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .font_semibold()
                                                    .text_color(c(p.err))
                                                    .child("这一步运行没有顺利通过"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(c(p.ink))
                                                    .child(if hr.error_plain.is_empty() {
                                                        "点击右侧按钮，直接让 AI 帮你查出原因并修好。".into()
                                                    } else {
                                                        hr.error_plain.clone()
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("err-ask-ai-human")
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.ask_ai_with_context(
                                                    format!("排查 · {sl}"),
                                                    json!({"kind": "step_error", "step_id": sid}),
                                                    ep.clone(),
                                                    true,
                                                    window,
                                                    cx,
                                                );
                                            }))
                                            .child(btn_mono(Some("bot"), "让 AI 排查并修复", p).h(px(28.)).text_size(px(12.))),
                                    ),
                            )
                        })
                        // 2. 顶部一句白话核心结论横幅
                        .when(hr.ok, |d| {
                            d.child(
                                div()
                                    .relative()
                                    .rounded(px(9.))
                                    .bg(c(p.surface))
                                    .border_1()
                                    .border_color(c(p.ok_border))
                                    .pl(px(16.))
                                    .pr(px(14.))
                                    .py(px(10.))
                                    .h_flex()
                                    .items_start()
                                    .gap(px(9.))
                                    .child(left_bar(8.0, 0.0, 3.0, p.ok))
                                    .child(div().pt(px(2.)).child(lucide_icon("circle-check", 15.0, p.ok)))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(13.))
                                            .line_height(px(19.5))
                                            .font_medium()
                                            .text_color(c(p.ink))
                                            .child(hr.headline.clone()),
                                    ),
                            )
                        })
                        // 3. 音视频成品快捷打开条（若有）
                        .when(!av_media.is_empty(), |d| {
                            d.child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(8.))
                                    .children(av_media.iter().enumerate().map(|(ai, (albl, apath, akind))| {
                                        let po = apath.clone();
                                        let kind_cn = if akind == "video" { "视频成品" } else { "音频成品" };
                                        div()
                                            .id(SharedString::from(format!("tr-av-{ai}")))
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(6.))
                                            .rounded(px(7.))
                                            .bg(c(p.surface))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .h_flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .text_size(px(12.))
                                            .font_medium()
                                            .text_color(c(p.ink))
                                            .on_click(move |_, _, _| open_file_in_os(&po))
                                            .child(lucide_icon("play", 12.0, p.accent))
                                            .child(format!("播放{kind_cn} · {albl}"))
                                    })),
                            )
                        })
                        // 4A. 完整文稿阅读模式（当产出包含 .md / .srt 且用户选中或无条目时）
                        .when((view_tab == 2 || hr.items.is_empty()) && !hr.docs.is_empty(), |d| {
                            d.children(hr.docs.iter().enumerate().map(|(di, doc)| {
                                let po = doc.path.clone();
                                div()
                                    .rounded(px(10.))
                                    .bg(c(p.surface))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .p(px(14.))
                                    .v_flex()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_semibold()
                                                    .text_color(c(p.ink))
                                                    .child(doc.label.clone()),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!("tr-doc-open-{di}")))
                                                    .cursor_pointer()
                                                    .on_click(move |_, _, _| open_file_in_os(&po))
                                                    .child(btn_outline(Some("folder-open"), "打开文件", p).h(px(24.)).text_size(px(11.))),
                                            ),
                                    )
                                    .child(selectable_markdown(
                                        SharedString::from(format!("tr-human-md-{di}")),
                                        doc.body.clone(),
                                    ))
                            }))
                        })
                        // 4B. 真实人类可读作品/候选结果卡片流（彻底告别 raw JSON！）
                        .when(view_tab != 2 && !hr.items.is_empty(), |d| {
                            d.child(
                                div()
                                    .v_flex()
                                    .gap(px(8.))
                                    .children(hr.items.iter().enumerate().map(|(ri, it)| {
                                        let url_open = it.url.clone();
                                        let title_ai = it.title.clone();
                                        let url_ai = it.url.clone();
                                        let sl_c = step_lbl_for_cards.clone();
                                        let sid_c = step_id_for_cards.clone();
                                        div()
                                            .relative()
                                            .rounded(px(10.))
                                            .bg(c(p.surface))
                                            .border_1()
                                            .border_color(c(if it.highlight { p.accent_border } else { p.border }))
                                            .pl(px(16.))
                                            .pr(px(12.))
                                            .py(px(10.))
                                            .v_flex()
                                            .gap(px(6.))
                                            .when(it.highlight, |x| x.child(left_bar(10.0, 0.0, 3.0, p.accent)))
                                            // 标题行：序号 + 完整标题 + 猎场/来源标签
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
                                                            .h_flex()
                                                            .items_start()
                                                            .gap(px(7.))
                                                            .child(
                                                                div()
                                                                    .flex_shrink_0()
                                                                    .mt(px(1.))
                                                                    .px(px(6.))
                                                                    .py(px(1.))
                                                                    .rounded(px(4.))
                                                                    .bg(c(if it.highlight { p.accent_soft } else { p.recess }))
                                                                    .text_size(px(11.))
                                                                    .font_semibold()
                                                                    .text_color(c(if it.highlight { p.accent } else { p.ink_muted }))
                                                                    .child(format!("#{}", ri + 1)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .text_size(px(13.))
                                                                    .line_height(px(18.5))
                                                                    .font_semibold()
                                                                    .text_color(c(p.ink))
                                                                    .child(it.title.clone()),
                                                            ),
                                                    )
                                                    .when(!it.badge.is_empty(), |x| {
                                                        x.child(
                                                            div()
                                                                .flex_shrink_0()
                                                                .max_w(px(210.))
                                                                .truncate()
                                                                .px(px(7.))
                                                                .py(px(2.))
                                                                .rounded(px(5.))
                                                                .bg(c(p.recess))
                                                                .text_size(px(11.))
                                                                .text_color(c(p.ink_secondary))
                                                                .child(it.badge.clone()),
                                                        )
                                                    }),
                                            )
                                            // 简介 / 钩子摘要
                                            .when(!it.subtitle.is_empty(), |x| {
                                                let short_sub: String = if it.subtitle.chars().count() > 140 {
                                                    format!("{}…", it.subtitle.chars().take(138).collect::<String>())
                                                } else {
                                                    it.subtitle.clone()
                                                };
                                                x.child(
                                                    div()
                                                        .text_size(px(12.))
                                                        .line_height(px(18.))
                                                        .text_color(c(p.ink_secondary))
                                                        .child(short_sub),
                                                )
                                            })
                                            // 底部指标芯片 + 一键操作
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
                                                            .flex()
                                                            .flex_wrap()
                                                            .items_center()
                                                            .gap(px(6.))
                                                            .when(!it.author.is_empty(), |x| {
                                                                x.child(
                                                                    div()
                                                                        .text_size(px(11.5))
                                                                        .font_medium()
                                                                        .text_color(c(p.ink_muted))
                                                                        .child(format!("UP / 作者：{}", it.author)),
                                                                )
                                                            })
                                                            .children(it.metrics.iter().map(|m| {
                                                                div()
                                                                    .px(px(7.))
                                                                    .py(px(2.))
                                                                    .rounded(px(4.))
                                                                    .bg(c(p.slot_bg))
                                                                    .text_size(px(11.))
                                                                    .font_medium()
                                                                    .text_color(c(p.ink_secondary))
                                                                    .child(m.clone())
                                                            })),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .h_flex()
                                                            .items_center()
                                                            .gap(px(5.))
                                                            .when(!url_open.is_empty(), |x| {
                                                                x.child(
                                                                    div()
                                                                        .id(SharedString::from(format!("tr-item-url-{ri}")))
                                                                        .cursor_pointer()
                                                                        .on_click(move |_, _, _| open_file_in_os(&url_open))
                                                                        .child(btn_outline(Some("arrow-up-right"), "看原片", p).h(px(24.)).px(px(8.)).text_size(px(11.))),
                                                                )
                                                            })
                                                            .child(
                                                                div()
                                                                    .id(SharedString::from(format!("tr-item-ai-{ri}")))
                                                                    .cursor_pointer()
                                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                                        let prefill = format!(
                                                                            "关于步骤「{sl_c}」跑出来的这条结果《{title_ai}》，我想让你帮我调整："
                                                                        );
                                                                        this.ask_ai_with_context(
                                                                            format!("结果 · {title_ai}"),
                                                                            json!({
                                                                                "kind": "trial_item",
                                                                                "step_id": sid_c,
                                                                                "title": title_ai,
                                                                                "url": url_ai
                                                                            }),
                                                                            prefill,
                                                                            false,
                                                                            window,
                                                                            cx,
                                                                        );
                                                                    }))
                                                                    .child(btn_outline(Some("bot"), "让 AI 调整这条", p).h(px(24.)).px(px(8.)).text_size(px(11.))),
                                                            ),
                                                    ),
                                            )
                                    })),
                            )
                        })
                        // 4C. 无条目/无文稿时：清晰中文结果事实卡片（绝不吐 raw JSON！）
                        .when(hr.items.is_empty() && hr.docs.is_empty() && !hr.key_facts.is_empty(), |d| {
                            let mut rows_box = div().v_flex().gap(px(8.));
                            for pair in hr.key_facts.chunks(2) {
                                let mut r = div().flex().flex_row().items_stretch().gap(px(8.));
                                for (k, v) in pair {
                                    r = r.child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .rounded(px(8.))
                                            .bg(c(p.surface))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .px(px(12.))
                                            .py(px(10.))
                                            .v_flex()
                                            .gap(px(4.))
                                            .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child(k.clone()))
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .line_height(px(19.))
                                                    .font_medium()
                                                    .text_color(c(p.ink))
                                                    .child(v.clone()),
                                            ),
                                    );
                                }
                                if pair.len() == 1 {
                                    r = r.child(div().flex_1());
                                }
                                rows_box = rows_box.child(r);
                            }
                            d.child(rows_box)
                        })
                        .overflow_y_scrollbar(),
                )
                .into_any_element()
        } else if self.preview_mode == PreviewMode::SideBySide && has_compare_pair {
            let (left_lbl, left_path, right_lbl, right_path) =
                if let (Some((cl, cp)), Some((al, ap))) = (
                    cmp_visuals
                        .get(self.selected_visual_idx)
                        .or_else(|| cmp_visuals.first()),
                    active_img,
                ) {
                    (
                        format!("参考样本 · {cl}"),
                        cp.clone(),
                        format!("本次结果 · {al}"),
                        ap.clone(),
                    )
                } else {
                    (
                        visuals[0].0.clone(),
                        visuals[0].1.clone(),
                        visuals[1].0.clone(),
                        visuals[1].1.clone(),
                    )
                };
            div()
                .size_full()
                .p(px(12.))
                .h_flex()
                .gap(px(12.))
                .children(
                    [(left_lbl, left_path), (right_lbl, right_path)]
                        .into_iter()
                        .enumerate()
                        .map(|(ci, (lbl, path))| {
                            let lf = lbl.clone();
                            let pf = path.clone();
                            div()
                                .id(SharedString::from(format!("sbs-card-{ci}")))
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .cursor_pointer()
                                .v_flex()
                                .gap(px(5.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.active_modal = AuthorModal::ImageFullscreen {
                                        title: lf.clone(),
                                        path: pf.clone(),
                                    };
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_h_0()
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(c(p.border))
                                        .overflow_hidden()
                                        .child(
                                            img(PathBuf::from(&path))
                                                .w_full()
                                                .h_full()
                                                .object_fit(ObjectFit::Contain),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_center()
                                        .text_size(px(11.5))
                                        .text_color(c(p.ink_secondary))
                                        .child(lbl),
                                )
                        }),
                )
                .into_any_element()
        } else if self.preview_mode == PreviewMode::OnionSkin && has_compare_pair {
            let (base_path, top_path) = if let (Some((_, cp)), Some((_, ap))) = (
                cmp_visuals
                    .get(self.selected_visual_idx)
                    .or_else(|| cmp_visuals.first()),
                active_img,
            ) {
                (cp.clone(), ap.clone())
            } else {
                (visuals[0].1.clone(), visuals[1].1.clone())
            };
            div()
                .relative()
                .size_full()
                .p(px(10.))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .p(px(10.))
                        .child(
                            img(PathBuf::from(&base_path))
                                .w_full()
                                .h_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .p(px(10.))
                        .opacity(self.onion_opacity)
                        .child(
                            img(PathBuf::from(&top_path))
                                .w_full()
                                .h_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                )
                .into_any_element()
        } else if let Some((lbl, path)) = active_img.cloned() {
            let p_full = path.clone();
            let l_full = lbl.clone();
            let saved_anns: Vec<Value> = self
                .selected_trial
                .as_ref()
                .and_then(|t| t["annotations"].as_array())
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|a| {
                    a["image_index"].as_u64().unwrap_or(0) as usize == self.selected_visual_idx
                })
                .collect();

            let box_w = self.bbox_canvas_size.0.max(240.0);
            let box_h = self.bbox_canvas_size.1.max(120.0);
            let img_dims = self.cached_image_dims(&path);
            let (crx, cry, crw, crh) =
                compute_contain_image_rect((box_w - 12.0).max(1.0), (box_h - 12.0).max(1.0), img_dims);
            let eff_ox = 6.0 + crx;
            let eff_oy = 6.0 + cry;

            let mut img_stage = div()
                .id("trial-hero-img-box")
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .cursor_crosshair()
                .overflow_hidden()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        if this.picker_mode {
                            this.pick_target_for_ai(
                                format!("成品画面 · {l_full}"),
                                json!({"kind": "trial_media", "path": p_full}),
                                cx,
                            );
                            return;
                        }
                        this.bbox_dragging = true;
                        this.bbox_drag_start = (f32::from(ev.position.x), f32::from(ev.position.y));
                        this.bbox_active_img_dims = img_dims;
                        this.bbox_draft = None;
                        cx.notify();
                    }),
                )
                .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                    if !this.bbox_dragging || !ev.dragging() {
                        return;
                    }
                    let mx = f32::from(ev.position.x);
                    let my = f32::from(ev.position.y);
                    let (ox, oy) = this.bbox_canvas_origin;
                    let bw = (this.bbox_canvas_size.0 - 12.0).max(1.0);
                    let bh = (this.bbox_canvas_size.1 - 12.0).max(1.0);
                    let (crx, cry, crw, crh) =
                        compute_contain_image_rect(bw, bh, this.bbox_active_img_dims);
                    let img_ox = ox + 6.0 + crx;
                    let img_oy = oy + 6.0 + cry;
                    let x0 = ((this.bbox_drag_start.0 - img_ox) / crw).clamp(0.0, 1.0);
                    let y0 = ((this.bbox_drag_start.1 - img_oy) / crh).clamp(0.0, 1.0);
                    let x1 = ((mx - img_ox) / crw).clamp(0.0, 1.0);
                    let y1 = ((my - img_oy) / crh).clamp(0.0, 1.0);
                    let rw = (x1 - x0).abs();
                    let rh = (y1 - y0).abs();
                    if rw > 0.02 && rh > 0.02 {
                        this.bbox_draft = Some(BboxRect {
                            x: x0.min(x1),
                            y: y0.min(y1),
                            w: rw,
                            h: rh,
                        });
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.bbox_dragging {
                            this.bbox_dragging = false;
                            cx.notify();
                        }
                    }),
                )
                .child(
                    gpui_kit::canvas(
                        {
                            let entity = cx.entity().downgrade();
                            move |bounds: Bounds<Pixels>, _window, cx| {
                                let _ = entity.update(cx, |this, _| {
                                    this.bbox_canvas_origin =
                                        (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                                    this.bbox_canvas_size =
                                        (f32::from(bounds.size.width), f32::from(bounds.size.height));
                                });
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .p(px(6.))
                        .child(
                            img(PathBuf::from(&path))
                                .w_full()
                                .h_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                );

            for (ai, ann) in saved_anns.iter().enumerate() {
                let bx = ann["bbox"]["x"].as_f64().unwrap_or(0.0) as f32;
                let by = ann["bbox"]["y"].as_f64().unwrap_or(0.0) as f32;
                let bw = ann["bbox"]["w"].as_f64().unwrap_or(0.0) as f32;
                let bh = ann["bbox"]["h"].as_f64().unwrap_or(0.0) as f32;
                if bw > 0.01 && bh > 0.01 && !(bx == 0.0 && by == 0.0 && bw >= 0.99 && bh >= 0.99) {
                    img_stage = img_stage.child(
                        div()
                            .absolute()
                            .left(px(eff_ox + bx * crw))
                            .top(px(eff_oy + by * crh))
                            .w(px(bw * crw))
                            .h(px(bh * crh))
                            .border_2()
                            .border_color(c(p.warn))
                            .bg(rgba(0xF59E0B22))
                            .child(
                                div()
                                    .px(px(4.))
                                    .bg(c(p.warn))
                                    .text_color(c(0x09090B))
                                    .text_size(px(10.))
                                    .child(format!("#{}", ai + 1)),
                            ),
                    );
                }
            }

            if let Some(bb) = self.bbox_draft {
                img_stage = img_stage.child(
                    div()
                        .absolute()
                        .left(px(eff_ox + bb.x * crw))
                        .top(px(eff_oy + bb.y * crh))
                        .w(px(bb.w * crw))
                        .h(px(bb.h * crh))
                        .border_2()
                        .border_color(c(p.accent))
                        .bg(rgba(0x34D39924)),
                );
            }

            div()
                .size_full()
                .p(px(8.))
                .h_flex()
                .gap(px(10.))
                .child(img_stage)
                .when(visuals.len() > 1, |d| {
                    d.child(
                        div()
                            .w(px(82.))
                            .flex_shrink_0()
                            .v_flex()
                            .justify_center()
                            .gap(px(8.))
                            .children(visuals.iter().take(4).enumerate().map(|(vi, (_, vpath))| {
                                let act = vi == self.selected_visual_idx;
                                div()
                                    .id(SharedString::from(format!("vis-thumb-{vi}")))
                                    .relative()
                                    .w(px(82.))
                                    .h(px(52.))
                                    .cursor_pointer()
                                    .rounded(px(6.))
                                    .overflow_hidden()
                                    .border_1()
                                    .border_color(c(if act { p.accent } else { p.border }))
                                    .when(!act, |x| x.opacity(0.65))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.selected_visual_idx = vi;
                                        this.bbox_draft = None;
                                        cx.notify();
                                    }))
                                    .child(
                                        img(PathBuf::from(vpath))
                                            .w_full()
                                            .h_full()
                                            .object_fit(ObjectFit::Cover),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .right(px(3.))
                                            .bottom(px(3.))
                                            .px(px(4.))
                                            .rounded(px(3.))
                                            .bg(c(p.page))
                                            .text_size(px(9.5))
                                            .text_color(c(p.ink))
                                            .child(format!("{}/{}", vi + 1, visuals.len())),
                                    )
                            })),
                    )
                })
                .into_any_element()
        } else {
            div().size_full().into_any_element()
        };

        // 历史运行记录下拉浮层（全中文展示）
        let history_popover = if self.trial_history_menu_open && !step_trials.is_empty() {
            Some(
                div()
                    .absolute()
                    .top(px(36.))
                    .right(px(16.))
                    .w(px(240.))
                    .rounded(px(9.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border_strong))
                    .shadow_md()
                    .p(px(5.))
                    .v_flex()
                    .gap(px(2.))
                    .children(step_trials.iter().take(6).enumerate().map(|(ti, tr)| {
                        let tid = tr["trial_id"]
                            .as_str()
                            .or_else(|| tr["id"].as_str())
                            .unwrap_or("")
                            .to_owned();
                        let locked = tr["is_locked"].as_bool().unwrap_or(false);
                        let act = tid == cur_tid;
                        let is_cmp = !cmp_tid.is_empty() && tid == cmp_tid;
                        let tid_c = tid.clone();
                        div()
                            .id(SharedString::from(format!("hist-tr-{ti}")))
                            .cursor_pointer()
                            .h(px(30.))
                            .px(px(9.))
                            .rounded(px(6.))
                            .bg(c(if act { p.accent_soft } else { p.surface }))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(12.))
                            .text_color(c(if act { p.ink } else { p.ink_secondary }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.trial_history_menu_open = false;
                                this.open_trial_by_id(&tid_c, cx);
                            }))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .when(locked, |d| d.child(lucide_icon("lock", 11.0, p.ok)))
                                    .child(human_trial_label(&tid)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(c(if is_cmp { p.ok } else { p.ink_muted }))
                                    .child(if is_cmp {
                                        "对比样本"
                                    } else if act {
                                        "当前"
                                    } else {
                                        ""
                                    }),
                            )
                    }))
                    .when(!cur_tid.is_empty(), |d| {
                        d.child(div().my(px(3.)).h(px(1.)).bg(c(p.border)))
                            .child(
                                div()
                                    .id("set-cmp-baseline")
                                    .cursor_pointer()
                                    .h(px(28.))
                                    .px(px(9.))
                                    .rounded(px(6.))
                                    .h_flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(11.5))
                                    .text_color(c(p.ink_secondary))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trial_history_menu_open = false;
                                        this.set_current_trial_as_compare_baseline(cx);
                                        this.set_toast("已将本次结果设为对比参考样本", cx);
                                    }))
                                    .child(lucide_icon("layers", 11.5, p.ink_muted))
                                    .child("把本次结果设为对比样本"),
                            )
                    }),
            )
        } else {
            None
        };

        let left_pane = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .v_flex()
            .child(left_toolbar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .mx(px(16.))
                    .mb(px(12.))
                    .rounded(px(10.))
                    .bg(c(p.recess))
                    .border_1()
                    .border_color(c(p.border))
                    .overflow_hidden()
                    .child(stage_inner),
            )
            .when_some(history_popover, |d, pop| d.child(pop));

        // ===== 右侧 344px「本步验收与改动」面板（彻底取代 `data_trace`！） =====
        let kpis = human_res
            .as_ref()
            .map(|h| h.kpis.clone())
            .unwrap_or_else(|| {
                vec![
                    ("执行结论".into(), "待运行".into(), "normal"),
                    ("执行耗时".into(), "—".into(), "normal"),
                    ("核心产出".into(), "—".into(), "normal"),
                ]
            });
        let key_facts = human_res
            .as_ref()
            .map(|h| h.key_facts.clone())
            .unwrap_or_default();

        let step_lbl_ai1 = step_label.clone();
        let step_lbl_ai2 = step_label.clone();
        let step_lbl_ai3 = step_label.clone();
        let step_lbl_ai_main = step_label.clone();
        let step_no_main = step_no.clone();
        let sid_ai1 = cur_step_id.to_owned();
        let sid_ai2 = cur_step_id.to_owned();
        let sid_ai3 = cur_step_id.to_owned();
        let sid_ai_main = cur_step_id.to_owned();

        let right_aside = div()
            .w(px(344.))
            .flex_shrink_0()
            .h_full()
            .border_l_1()
            .border_color(c(p.border))
            .bg(c(p.rail))
            .v_flex()
            // 40px 中文标题行
            .child(
                div()
                    .h(px(40.))
                    .flex_shrink_0()
                    .px(px(16.))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .child(lucide_icon("circle-check", 13.0, p.accent))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_semibold()
                                    .text_color(c(p.ink))
                                    .child("本步验收与改动"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(p.ink_muted))
                            .child(human_trial_label(&cur_tid)),
                    ),
            )
            // 可滚动内容：中文指标网格 + 关键结论 + 一键让 AI 调整芯片
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .size_full()
                            .px(px(16.))
                            .pb(px(8.))
                            .v_flex()
                            .gap(px(10.))
                            // 指标网格
                            .child(
                                div()
                                    .rounded(px(9.))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .bg(c(p.surface))
                                    .overflow_hidden()
                                    .h_flex()
                                    .children(kpis.into_iter().take(3).enumerate().map(|(mi, (k, v, tone))| {
                                        let vcol = match tone {
                                            "ok" => p.ok,
                                            "err" => p.err,
                                            "warn" => p.warn,
                                            _ => p.ink,
                                        };
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .when(mi > 0, |d| d.border_l_1().border_color(c(p.line_soft)))
                                            .px(px(10.))
                                            .py(px(8.))
                                            .v_flex()
                                            .gap(px(2.))
                                            .child(div().text_size(px(10.5)).text_color(c(p.ink_muted)).child(k))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(12.5))
                                                    .font_semibold()
                                                    .text_color(c(vcol))
                                                    .child(v),
                                            )
                                    })),
                            )
                            // 关键中文结论列表（零英文 snake_case！）
                            .when(!key_facts.is_empty(), |d| {
                                d.child(
                                    div()
                                        .rounded(px(9.))
                                        .border_1()
                                        .border_color(c(p.border))
                                        .bg(c(p.surface))
                                        .px(px(12.))
                                        .py(px(9.))
                                        .v_flex()
                                        .gap(px(6.))
                                        .children(key_facts.into_iter().take(6).map(|(k, v)| {
                                            div()
                                                .h_flex()
                                                .items_start()
                                                .justify_between()
                                                .gap(px(10.))
                                                .text_size(px(12.))
                                                .child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .text_color(c(p.ink_muted))
                                                        .child(k),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_right()
                                                        .font_medium()
                                                        .text_color(c(p.ink))
                                                        .child(v),
                                                )
                                        })),
                                )
                            })
                            // 一键告诉 AI 怎么改
                            .child(
                                div()
                                    .v_flex()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_medium()
                                            .text_color(c(p.ink_muted))
                                            .child("想参与改动？点一下直接让 AI 干活"),
                                    )
                                    .child(
                                        div()
                                            .id("quick-ai-explain")
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(7.))
                                            .rounded(px(7.))
                                            .bg(c(p.surface))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .h_flex()
                                            .items_center()
                                            .justify_between()
                                            .text_size(px(12.))
                                            .text_color(c(p.ink_secondary))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                let prompt = format!(
                                                    "请用通俗大白话给我总结第 {step_no} 步「{step_lbl_ai1}」这次跑出来的结果，告诉我值不值得往下跑、哪里可以更好。"
                                                );
                                                this.ask_ai_with_context(
                                                    format!("解读 · {step_lbl_ai1}"),
                                                    json!({"kind": "trial_explain", "step_id": sid_ai1}),
                                                    prompt,
                                                    true,
                                                    window,
                                                    cx,
                                                );
                                            }))
                                            .child("用白话帮我解读这份结果")
                                            .child(lucide_icon("arrow-right", 12.0, p.ink_muted)),
                                    )
                                    .child(
                                        div()
                                            .id("quick-ai-direction")
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(7.))
                                            .rounded(px(7.))
                                            .bg(c(p.surface))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .h_flex()
                                            .items_center()
                                            .justify_between()
                                            .text_size(px(12.))
                                            .text_color(c(p.ink_secondary))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                let prompt = format!(
                                                    "步骤「{step_lbl_ai2}」目前的结果我还不够满意，帮我换一批更抓人眼球的方向，我希望偏向："
                                                );
                                                this.ask_ai_with_context(
                                                    format!("改方向 · {step_lbl_ai2}"),
                                                    json!({"kind": "step_tune", "step_id": sid_ai2}),
                                                    prompt,
                                                    false,
                                                    window,
                                                    cx,
                                                );
                                            }))
                                            .child("不满意，换一批题材或风格方向")
                                            .child(lucide_icon("arrow-right", 12.0, p.ink_muted)),
                                    )
                                    .child(
                                        div()
                                            .id("quick-ai-strict")
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(7.))
                                            .rounded(px(7.))
                                            .bg(c(p.surface))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .h_flex()
                                            .items_center()
                                            .justify_between()
                                            .text_size(px(12.))
                                            .text_color(c(p.ink_secondary))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                let prompt = format!(
                                                    "请帮我把步骤「{step_lbl_ai3}」的筛选/生成标准调得更严格一点，只留下质量最高的结果。"
                                                );
                                                this.ask_ai_with_context(
                                                    format!("提标准 · {step_lbl_ai3}"),
                                                    json!({"kind": "step_tune", "step_id": sid_ai3}),
                                                    prompt,
                                                    false,
                                                    window,
                                                    cx,
                                                );
                                            }))
                                            .child("标准太松了，帮我调严格一点")
                                            .child(lucide_icon("arrow-right", 12.0, p.ink_muted)),
                                    ),
                            )
                            // 画面框选批注条（仅当在图片上拖出批注框时出现）
                            .when(is_image && self.bbox_draft.is_some(), |d| {
                                d.child(
                                    div()
                                        .p(px(10.))
                                        .rounded(px(8.))
                                        .bg(c(p.accent_soft))
                                        .border_1()
                                        .border_color(c(p.accent_border))
                                        .v_flex()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .font_semibold()
                                                .text_color(c(p.accent))
                                                .child("已框选画面局部，说说想怎么改："),
                                        )
                                        .child(
                                            div()
                                                .h_flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .child(div().flex_1().min_w_0().child(Input::new(&self.annotation_input)))
                                                .child(
                                                    div()
                                                        .id("submit-bbox-ann")
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                            this.submit_trial_annotation(window, cx);
                                                        }))
                                                        .child(btn_mono(None, "发给 AI", p).h(px(28.)).px(px(10.)).text_size(px(11.5))),
                                                ),
                                        ),
                                )
                            })
                            .overflow_y_scrollbar(),
                    ),
            )
            // 底部双等宽主操作按钮
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(16.))
                    .py(px(10.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("stage-promote-btn")
                            .flex_1()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| this.promote_selected_trial(cx)))
                            .child(
                                btn_outline(
                                    Some(if is_locked { "check" } else { "lock" }),
                                    if is_locked { "已锁定满意样本" } else { "锁定为满意样本" },
                                    p,
                                )
                                .w_full()
                                .h(px(30.))
                                .text_size(px(12.)),
                            ),
                    )
                    .child(
                        div()
                            .id("stage-send-ai-diag")
                            .flex_1()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let prompt = format!(
                                    "请根据第 {step_no_main} 步「{step_lbl_ai_main}」的当前结果，按我的想法做调整："
                                );
                                this.ask_ai_with_context(
                                    format!("调整 · {step_lbl_ai_main}"),
                                    json!({"kind": "step", "step_id": sid_ai_main}),
                                    prompt,
                                    false,
                                    window,
                                    cx,
                                );
                            }))
                            .child(
                                btn_mono(Some("bot"), "让 AI 改这一步", p)
                                    .w_full()
                                    .h(px(30.))
                                    .text_size(px(12.)),
                            ),
                    ),
            );

        div()
            .size_full()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_row()
            .items_stretch()
            .child(left_pane)
            .child(right_aside)
    }

    fn seg_mode_btn(
        &self,
        id: &'static str,
        mode: PreviewMode,
        lbl: &'static str,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let act = self.preview_mode == mode;
        div().child(
            div()
                .id(id)
                .cursor_pointer()
                .h(px(20.))
                .px(px(8.))
                .rounded(px(4.))
                .bg(c(if act { p.surface } else { p.recess }))
                .h_flex()
                .items_center()
                .text_size(px(11.5))
                .font_medium()
                .text_color(c(if act { p.ink } else { p.ink_muted }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.preview_mode = mode;
                    cx.notify();
                }))
                .child(lbl),
        )
    }

    /// 人工接力子视图（仅当确实存在需要人工投递的素材槽位时才展示）。
    fn render_human_relay_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let cur_step_id = self
            .metro_nodes
            .get(self.selected_step_idx)
            .map(|n| n.id.clone())
            .unwrap_or_default();
        let items_map = self
            .relay_state
            .as_ref()
            .and_then(|r| r["items"].as_object())
            .cloned()
            .unwrap_or_default();
        let mut item_ids: Vec<String> = items_map.keys().cloned().collect();
        item_ids.sort();
        let first_slot = item_ids.first().cloned().unwrap_or_else(|| "slot_1".into());

        div()
            .size_full()
            .p(px(14.))
            .v_flex()
            .gap(px(10.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id("relay-scan-btn")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.scan_relay_downloads(cx);
                                    }))
                                    .child(btn_outline(Some("search"), "扫描下载目录", p).h(px(26.)).text_size(px(11.5))),
                            )
                            .child(
                                div()
                                    .id("relay-refresh-btn")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.load_human_relay_state(cx);
                                    }))
                                    .child(btn_outline(Some("refresh-cw"), "刷新状态", p).h(px(26.)).text_size(px(11.5))),
                            ),
                    )
                    .child(
                        div()
                            .id("relay-continue-btn")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_step_trial(true, cx);
                            }))
                            .child(btn_run(Some("check"), "素材齐了，继续往下跑", p).h(px(26.)).px(px(10.)).text_size(px(11.5))),
                    ),
            )
            .when(!self.relay_downloads.is_empty(), |d| {
                d.child(
                    div()
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(c(p.surface))
                        .border_1()
                        .border_color(c(p.border))
                        .v_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(c(p.ink_muted))
                                .child("最近下载的媒体文件（点击一键填入）"),
                        )
                        .child(div().flex().flex_wrap().gap(px(6.)).children(
                            self.relay_downloads.iter().take(8).enumerate().map(|(di, dl)| {
                                let name = dl["file_name"]
                                    .as_str()
                                    .or_else(|| dl["name"].as_str())
                                    .unwrap_or("文件")
                                    .to_owned();
                                let path = dl["abs_path"]
                                    .as_str()
                                    .or_else(|| dl["path"].as_str())
                                    .unwrap_or("")
                                    .to_owned();
                                let sid = cur_step_id.clone();
                                let slot_c = first_slot.clone();
                                div()
                                    .id(SharedString::from(format!("relay-dl-{di}")))
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(5.))
                                    .bg(c(p.recess))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .text_size(px(11.5))
                                    .text_color(c(p.ink_secondary))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.submit_relay_item_path(
                                            sid.clone(),
                                            slot_c.clone(),
                                            path.clone(),
                                            cx,
                                        );
                                    }))
                                    .child(format!("+ {name}"))
                            }),
                        )),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .size_full()
                            .v_flex()
                            .gap(px(6.))
                            .children(item_ids.into_iter().enumerate().map(|(ii, iid)| {
                                let entry = items_map.get(&iid).cloned().unwrap_or(Value::Null);
                                let st = entry["status"].as_str().unwrap_or("pending").to_owned();
                                let path = entry["file_path"]
                                    .as_str()
                                    .or_else(|| entry["path"].as_str())
                                    .unwrap_or("")
                                    .to_owned();
                                let orig = entry["orig_name"]
                                    .as_str()
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or(if path.is_empty() { "待选择素材" } else { &path })
                                    .to_owned();
                                let sid1 = cur_step_id.clone();
                                let sid2 = cur_step_id.clone();
                                let sid3 = cur_step_id.clone();
                                let sid4 = cur_step_id.clone();
                                let iid1 = iid.clone();
                                let iid2 = iid.clone();
                                let iid3 = iid.clone();
                                let iid4 = iid.clone();
                                let path_open = path.clone();

                                div()
                                    .px(px(12.))
                                    .py(px(8.))
                                    .rounded(px(8.))
                                    .bg(c(p.surface))
                                    .border_1()
                                    .border_color(c(if st == "approved" { p.ok_border } else { p.border }))
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .v_flex()
                                            .child(
                                                div()
                                                    .h_flex()
                                                    .items_center()
                                                    .gap(px(6.))
                                                    .child(dot(match st.as_str() {
                                                        "approved" | "uploaded" => p.ok,
                                                        "skipped" => p.warn,
                                                        _ => p.ink_muted,
                                                    }))
                                                    .child(
                                                        div()
                                                            .truncate()
                                                            .text_size(px(12.5))
                                                            .font_medium()
                                                            .text_color(c(p.ink))
                                                            .child(orig),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .h_flex()
                                            .gap(px(5.))
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!("relay-up-{ii}")))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.upload_relay_item_from_disk(
                                                            sid1.clone(),
                                                            iid1.clone(),
                                                            cx,
                                                        );
                                                    }))
                                                    .child(btn_outline(Some("upload"), "选文件", p).h(px(24.)).text_size(px(11.))),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!("relay-app-{ii}")))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.mutate_relay_item_status(
                                                            sid4.clone(),
                                                            iid4.clone(),
                                                            "approved",
                                                            "手动批准锁定",
                                                            cx,
                                                        );
                                                    }))
                                                    .child(btn_outline(Some("check"), "确认", p).h(px(24.)).text_size(px(11.))),
                                            )
                                            .when(!path_open.is_empty(), |d| {
                                                d.child(
                                                    div()
                                                        .id(SharedString::from(format!("relay-open-{ii}")))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(move |_, _, _, _| {
                                                            let _ = open_file_in_os(&path_open);
                                                        }))
                                                        .child(btn_outline(None, "打开", p).h(px(24.)).text_size(px(11.))),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!("relay-skip-{ii}")))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.mutate_relay_item_status(
                                                            sid2.clone(),
                                                            iid2.clone(),
                                                            "skipped",
                                                            "手动跳过",
                                                            cx,
                                                        );
                                                    }))
                                                    .child(btn_outline(None, "跳过", p).h(px(24.)).text_size(px(11.))),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!("relay-clr-{ii}")))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.clear_relay_item(sid3.clone(), iid3.clone(), cx);
                                                    }))
                                                    .child(btn_outline(None, "清空", p).h(px(24.)).text_size(px(11.))),
                                            ),
                                    )
                            }))
                            .overflow_y_scrollbar(),
                    ),
            )
            .into_any_element()
    }

    /// 渲染「本步设置」（100% AI-First 零手输参数设计：枚举选项点选即换，其余内容清晰中文解读 + 一键交由 AI 修改）。
    fn render_dock_slots_body(
        &self,
        node: Option<&crate::contract::MetroStepNode>,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let card_entry = self.current_catalog_card();
        let catalog_inputs: Vec<Value> = card_entry
            .and_then(|c| c["inputs"].as_array())
            .or_else(|| self.card_json["inputs"].as_array())
            .cloned()
            .unwrap_or_default();
        let input_meta = self
            .xray_json
            .as_ref()
            .and_then(|x| x["input_meta"].as_object());
        let step_keys: Vec<String> = node
            .map(|n| n.bound_input_keys.clone())
            .unwrap_or_default();
        let step_lbl = node
            .map(|n| n.label.clone())
            .unwrap_or_else(|| "当前步骤".into());
        let step_id = node.map(|n| n.id.clone()).unwrap_or_default();
        let step_locked = node.is_some_and(|n| n.freedom == "locked");

        let mut all_keys: Vec<String> = Vec::new();
        for k in &step_keys {
            if !all_keys.contains(k) {
                all_keys.push(k.clone());
            }
        }
        for inp in &catalog_inputs {
            if let Some(k) = inp["key"].as_str() {
                if !all_keys.iter().any(|x| x == k) {
                    all_keys.push(k.to_owned());
                }
            }
        }
        for k in self.effective_inputs.keys() {
            if !all_keys.contains(k) {
                all_keys.push(k.clone());
            }
        }

        let shown_keys: Vec<String> = if self.slots_only_selected_step && !step_keys.is_empty() {
            step_keys.clone()
        } else {
            all_keys.clone()
        };

        let mut grid_rows = div().v_flex().gap(px(12.));
        for pair in shown_keys.chunks(2) {
            let mut row_el = div().flex().flex_row().items_stretch().gap(px(12.));
            for key_ref in pair {
                let key = key_ref.clone();
                let inp_opt = catalog_inputs
                    .iter()
                    .find(|i| i["key"].as_str() == Some(key.as_str()));
                let label = input_meta
                    .and_then(|m| m.get(&key))
                    .and_then(|im| im["label"].as_str())
                    .or_else(|| inp_opt.and_then(|i| i["label"].as_str()))
                    .map(|l| l.split('（').next().unwrap_or(l).trim().to_owned())
                    .filter(|l| !l.is_empty())
                    .unwrap_or_else(|| key.clone());
                let desc = input_meta
                    .and_then(|m| m.get(&key))
                    .and_then(|im| im["description"].as_str().or_else(|| im["help"].as_str()))
                    .or_else(|| inp_opt.and_then(|i| i["description"].as_str()))
                    .unwrap_or("")
                    .to_owned();
                let raw_val = self
                    .effective_inputs
                    .get(&key)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let choices: Vec<Value> = inp_opt
                    .and_then(|i| i["choices"].as_array())
                    .cloned()
                    .unwrap_or_default();
                let is_hl = self.highlighted_slot_key.as_deref() == Some(key.as_str());
                let shared_steps: Vec<String> = self
                    .shared_arcs
                    .iter()
                    .find(|a| a.input_key == key)
                    .map(|a| {
                        a.step_indices
                            .iter()
                            .map(|i| format!("{:02}", i + 1))
                            .collect()
                    })
                    .unwrap_or_default();
                let is_keyword = choices.is_empty()
                    && (key.contains("keyword") || raw_val.contains(',') || raw_val.contains('，'));

                let key_focus = key.clone();
                let cur_human = human_scalar_value(&key, &raw_val, input_meta);
                let lbl_ai = label.clone();
                let key_ai = key.clone();
                let sl_ai = step_lbl.clone();
                let sid_ai = step_id.clone();
                let cur_ai = cur_human.clone();

                let mut field_card = div()
                    .id(SharedString::from(format!("slot-field-{key}")))
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(if is_hl { p.accent } else { p.border }))
                    .px(px(16.))
                    .py(px(13.))
                    .v_flex()
                    .gap(px(9.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.highlighted_slot_key = Some(key_focus.clone());
                        cx.notify();
                    }))
                    .when(is_hl, |d| d.child(left_bar(12.0, 0.0, 3.0, p.accent)))
                    // 头部：纯中文标题 + 联动提示 + 一键交由 AI 调整（零英文 snake_case 噪音！）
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
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .font_semibold()
                                            .text_color(c(p.ink))
                                            .child(label.clone()),
                                    )
                                    .when(shared_steps.len() > 1, |d| {
                                        d.child(
                                            div()
                                                .px(px(6.))
                                                .py(px(1.5))
                                                .rounded(px(4.))
                                                .bg(c(p.info_soft))
                                                .text_size(px(10.5))
                                                .text_color(c(p.info))
                                                .child(format!("同步作用于第 {} 步", shared_steps.join("、"))),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("slot-ask-ai-{key}")))
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        let prefill = format!(
                                            "请帮我修改「{lbl_ai}」（当前为：{cur_ai}），我想调整成："
                                        );
                                        this.ask_ai_with_context(
                                            format!("{sl_ai} · {lbl_ai}"),
                                            json!({
                                                "kind": "slot",
                                                "step_id": sid_ai,
                                                "input_key": key_ai
                                            }),
                                            prefill,
                                            false,
                                            window,
                                            cx,
                                        );
                                    }))
                                    .child(btn_outline(Some("bot"), "让 AI 帮我改", p).h(px(25.)).px(px(9.)).text_size(px(11.5))),
                            ),
                    )
                    .when(!desc.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(c(p.ink_secondary))
                                .child(desc),
                        )
                    });

                if !choices.is_empty() {
                    let is_open = self.open_enum_slot.as_deref() == Some(key.as_str());
                    let key_tog = key.clone();
                    field_card = field_card
                        .child(
                            div()
                                .id(SharedString::from(format!("slot-enum-trig-{key}")))
                                .cursor_pointer()
                                .min_h(px(36.))
                                .px(px(12.))
                                .py(px(7.))
                                .rounded(px(7.))
                                .bg(c(p.slot_bg))
                                .border_1()
                                .border_color(c(if is_open { p.accent } else { p.border }))
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .text_size(px(12.5))
                                .font_medium()
                                .text_color(c(p.ink))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if this.open_enum_slot.as_deref() == Some(key_tog.as_str()) {
                                        this.open_enum_slot = None;
                                    } else {
                                        this.open_enum_slot = Some(key_tog.clone());
                                    }
                                    cx.notify();
                                }))
                                .child(div().flex_1().min_w_0().child(cur_human.clone()))
                                .child(lucide_icon(
                                    if is_open { "chevron-up" } else { "chevron-down" },
                                    13.5,
                                    p.ink_secondary,
                                )),
                        )
                        .when(is_open, |d| {
                            d.child(
                                div()
                                    .rounded(px(8.))
                                    .bg(c(p.rail))
                                    .border_1()
                                    .border_color(c(p.border_strong))
                                    .p(px(5.))
                                    .v_flex()
                                    .gap(px(3.))
                                    .children(choices.iter().enumerate().map(|(ci, ch)| {
                                        let cv = ch.as_str().unwrap_or("").to_owned();
                                        let clbl = human_scalar_value(&key, &cv, input_meta);
                                        let act = cv == raw_val;
                                        let k_set = key.clone();
                                        let v_set = cv.clone();
                                        div()
                                            .id(SharedString::from(format!("slot-enum-opt-{key}-{ci}")))
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(7.))
                                            .rounded(px(6.))
                                            .bg(c(if act { p.accent_soft } else { p.rail }))
                                            .h_flex()
                                            .items_start()
                                            .justify_between()
                                            .gap(px(8.))
                                            .text_size(px(12.))
                                            .line_height(px(17.5))
                                            .text_color(c(if act { p.ink } else { p.ink_secondary }))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_enum_slot = None;
                                                this.set_slot_scalar(
                                                    &k_set,
                                                    v_set.clone(),
                                                    window,
                                                    cx,
                                                );
                                            }))
                                            .child(div().flex_1().min_w_0().child(clbl))
                                            .when(act, |x| x.child(lucide_icon("check", 12.5, p.ok)))
                                    })),
                            )
                        });
                } else if is_keyword {
                    // 关键词偏好词：纯可读胶囊展示 + 一键删除（彻底移除手写文本框！）
                    let tags = parse_keyword_tags(&raw_val);
                    field_card = field_card.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .when(tags.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(c(p.ink_muted))
                                        .child("当前未设特定偏好词 · 点右上角「让 AI 帮我改」告诉 AI 你想偏重的方向"),
                                )
                            })
                            .children(tags.into_iter().enumerate().map(|(ti, tag)| {
                                let k_rm = key.clone();
                                let t_rm = tag.clone();
                                div()
                                    .h(px(28.))
                                    .pl(px(10.))
                                    .pr(px(6.))
                                    .rounded(px(6.))
                                    .bg(c(p.slot_bg))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .h_flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_size(px(12.))
                                    .font_medium()
                                    .text_color(c(p.ink))
                                    .child(tag)
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("kw-rm-{key}-{ti}")))
                                            .cursor_pointer()
                                            .w(px(16.))
                                            .h(px(16.))
                                            .rounded(px(4.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(11.5))
                                            .text_color(c(p.ink_muted))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                // 修正参数顺序：remove=Some(t_rm), add=None
                                                this.mutate_keyword_slot(
                                                    &k_rm,
                                                    Some(t_rm.as_str()),
                                                    None,
                                                    window,
                                                    cx,
                                                );
                                            }))
                                            .child("×"),
                                    )
                            })),
                    );
                } else {
                    // 标量/链接类设置：清晰中文状态卡（零手写文本框！）
                    field_card = field_card.child(
                        div()
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(7.))
                            .bg(c(p.slot_bg))
                            .border_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(lucide_icon("sparkles", 13.0, p.accent))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.5))
                                    .font_medium()
                                    .text_color(c(p.ink))
                                    .child(format!("当前生效：{cur_human}")),
                            ),
                    );
                }

                row_el = row_el.child(field_card);
            }
            if pair.len() == 1 {
                row_el = row_el.child(div().flex_1());
            }
            grid_rows = grid_rows.child(row_el);
        }

        div()
            .size_full()
            .overflow_hidden()
            .child(
                div()
                    .size_full()
                    .px(px(16.))
                    .pt(px(14.))
                    .pb(px(16.))
                    .v_flex()
                    .gap(px(12.))
                    .when(shown_keys.is_empty(), |d| {
                        let sl = step_lbl.clone();
                        let sid = step_id.clone();
                        d.child(
                            div()
                                .rounded(px(10.))
                                .bg(c(p.surface))
                                .border_1()
                                .border_color(c(p.border))
                                .p(px(20.))
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .v_flex()
                                        .gap(px(3.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_semibold()
                                                .text_color(c(p.ink))
                                                .child("这一步是全自动执行的，无需手动配置选项"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(c(p.ink_muted))
                                                .child("如果你想调整这一步的做法或产出风格，直接让 AI 助手帮你改即可。"),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("empty-slots-ask-ai")
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.ask_ai_with_context(
                                                format!("调整步骤 · {sl}"),
                                                json!({"kind": "step", "step_id": sid}),
                                                format!("我想调整步骤「{sl}」的做法，希望它："),
                                                false,
                                                window,
                                                cx,
                                            );
                                        }))
                                        .child(btn_mono(Some("bot"), "让 AI 调整这步", p).h(px(30.)).text_size(px(12.))),
                                ),
                        )
                    })
                    .when(!shown_keys.is_empty(), |d| d.child(grid_rows))
                    // 底部 AI 优先提示 + 查看全部切换（彻底移除 raw JSON 插槽定义编辑器！）
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(11.5))
                            .text_color(c(p.ink_muted))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .when(step_locked, |d| d.child(lucide_icon("lock", 11.5, p.ink_muted)))
                                    .child(if step_locked {
                                        "这一步为稳定固定流程 · 如需调整请直接告诉右侧 AI 助手"
                                    } else {
                                        "无需手写任何参数 — 枚举项直接点选切换，其余修改点卡片上的「让 AI 帮我改」"
                                    }),
                            )
                            .child(
                                div()
                                    .id("slots-scope-toggle")
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(3.))
                                    .rounded(px(5.))
                                    .bg(c(p.surface))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .text_color(c(p.ink_secondary))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.slots_only_selected_step = !this.slots_only_selected_step;
                                        cx.notify();
                                    }))
                                    .child(if self.slots_only_selected_step {
                                        format!("查看全套方案全部设置 ({} 项)", all_keys.len())
                                    } else {
                                        "仅看本步相关设置".to_owned()
                                    }),
                            ),
                    )
                    .overflow_y_scrollbar(),
            )
    }

    /// 渲染「运行记录」（全中文状态标签，干净可读）。
    fn render_dock_logs_body(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let cur_step = self.metro_nodes.get(self.selected_step_idx);
        let cur_step_id = cur_step.map(|n| n.id.as_str()).unwrap_or("");
        let step_no = format!("{:02}", self.selected_step_idx + 1);

        let shown: Vec<&AuthorLogEntry> = self
            .logs
            .iter()
            .filter(|e| !self.log_only_selected_step || e.step_id == cur_step_id)
            .collect();

        let toolbar = div()
            .h(px(40.))
            .flex_shrink_0()
            .px(px(16.))
            .h_flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .h(px(26.))
                    .p(px(2.))
                    .rounded(px(6.))
                    .bg(c(p.recess))
                    .border_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .gap(px(2.))
                    .child(
                        div()
                            .id("log-scope-all")
                            .cursor_pointer()
                            .h(px(20.))
                            .px(px(8.))
                            .rounded(px(4.))
                            .bg(c(if !self.log_only_selected_step {
                                p.surface
                            } else {
                                p.recess
                            }))
                            .h_flex()
                            .items_center()
                            .text_size(px(11.5))
                            .font_medium()
                            .text_color(c(if !self.log_only_selected_step {
                                p.ink
                            } else {
                                p.ink_muted
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.log_only_selected_step = false;
                                cx.notify();
                            }))
                            .child("全部记录"),
                    )
                    .child(
                        div()
                            .id("log-scope-step")
                            .cursor_pointer()
                            .h(px(20.))
                            .px(px(8.))
                            .rounded(px(4.))
                            .bg(c(if self.log_only_selected_step {
                                p.surface
                            } else {
                                p.recess
                            }))
                            .h_flex()
                            .items_center()
                            .text_size(px(11.5))
                            .font_medium()
                            .text_color(c(if self.log_only_selected_step {
                                p.ink
                            } else {
                                p.ink_muted
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.log_only_selected_step = true;
                                cx.notify();
                            }))
                            .child(format!("仅第 {step_no} 步")),
                    ),
            )
            .child(
                div()
                    .id("dock-log-follow")
                    .cursor_pointer()
                    .h_flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(c(p.ink_muted))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dock_logs_follow = !this.dock_logs_follow;
                        cx.notify();
                    }))
                    .child(toggle_pill(self.dock_logs_follow, p))
                    .child("自动滚到最新"),
            )
            .child(
                div()
                    .ml_auto()
                    .text_size(px(11.5))
                    .text_color(c(p.ink_muted))
                    .child(format!("共 {} 条", shown.len())),
            )
            .child(
                div()
                    .id("dock-log-clear")
                    .cursor_pointer()
                    .h(px(24.))
                    .px(px(8.))
                    .rounded(px(5.))
                    .h_flex()
                    .items_center()
                    .text_size(px(12.))
                    .text_color(c(p.ink_secondary))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.logs.clear();
                        cx.notify();
                    }))
                    .child("清空"),
            );

        div()
            .flex_1()
            .min_h_0()
            .v_flex()
            .child(toolbar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .mx(px(16.))
                    .mb(px(12.))
                    .rounded(px(8.))
                    .bg(c(p.recess))
                    .border_1()
                    .border_color(c(p.border))
                    .px(px(12.))
                    .py(px(8.))
                    .child(
                        div()
                            .size_full()
                            .v_flex()
                            .gap(px(4.))
                            .when(shown.is_empty(), |d| {
                                d.child(
                                    div()
                                        .py(px(20.))
                                        .text_center()
                                        .text_size(px(12.))
                                        .text_color(c(p.ink_muted))
                                        .child("暂无运行记录"),
                                )
                            })
                            .children(shown.into_iter().map(|entry| {
                                let (lv_txt, lv_col, lv_bg) = match entry.level {
                                    AuthorLogLevel::Ok => ("完成", p.ok, p.ok_soft),
                                    AuthorLogLevel::Warn => ("提醒", p.warn, p.warn_soft),
                                    AuthorLogLevel::Err => ("异常", p.err, p.err_soft),
                                    AuthorLogLevel::Info => ("记录", p.ink_muted, p.surface),
                                };
                                let step_cn = self
                                    .metro_nodes
                                    .iter()
                                    .find(|n| n.id == entry.step_id)
                                    .map(|n| n.label.clone())
                                    .unwrap_or_else(|| match entry.step_id.as_str() {
                                        "system" => "系统".into(),
                                        "slots" => "设置".into(),
                                        "picker" => "点选".into(),
                                        "deploy" => "部署".into(),
                                        "export" => "导出".into(),
                                        _ => "流程".into(),
                                    });
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .text_size(px(12.))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_color(c(p.ink_muted))
                                            .child(entry.time.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded(px(4.))
                                            .bg(c(lv_bg))
                                            .text_size(px(10.5))
                                            .font_medium()
                                            .text_color(c(lv_col))
                                            .child(lv_txt),
                                    )
                                    .child(
                                        div()
                                            .w(px(90.))
                                            .flex_shrink_0()
                                            .truncate()
                                            .text_color(c(p.ink_muted))
                                            .child(step_cn),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_color(c(p.ink))
                                            .child(entry.message.clone()),
                                    )
                            }))
                            .overflow_y_scrollbar(),
                    ),
            )
    }
}
