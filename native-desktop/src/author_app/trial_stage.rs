//! 1:1 还原 GitHub origin/main `.bottom-dock` 底部大试跑台（历史试跑切换、真并排对比、真叠图对比、鼠标拖框 Bbox 批注与回显、结构化 data_trace 卡片、报错一键发给 AI、完整人工接力写入链、枚举真下拉列表）。

use crate::author_app::AuthorDeskApp;
use crate::author_app::state::*;
use crate::contract::parse_keyword_tags;
use crate::runtime_app::state::{format_duration_ms, open_file_in_os};
use crate::theme::c;
use crate::widgets::{icon_label, lucide_icon, micro_badge, micro_icon_badge, selectable_code_block, status_dot};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, StyledExt};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, Context, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement, Pixels, SharedString,
    StatefulInteractiveElement, Styled, StyledImage as _, div, img, px, rgba,
};
use serde_json::{Value, json};
use std::path::PathBuf;

impl AuthorDeskApp {
    /// 底部可折叠大试跑台（支持高度调节、实拍试跑 / 插槽调参 / 运行日志 三页切换）
    pub fn render_github_bottom_dock(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let node = self.metro_nodes.get(self.selected_step_idx).cloned();
        let step_label = node
            .as_ref()
            .map(|n| n.label.clone())
            .unwrap_or_else(|| "本次试跑结果".into());
        let (visuals, trace_pretty) = self
            .selected_trial
            .as_ref()
            .map(extract_trial_visuals)
            .unwrap_or_else(|| (Vec::new(), String::new()));
        let trial_dur = self
            .selected_trial
            .as_ref()
            .and_then(|t| t["elapsed_ms"].as_u64().or_else(|| t["duration_ms"].as_u64()))
            .map(format_duration_ms)
            .unwrap_or_else(|| "未试跑".into());
        let is_locked = self
            .selected_trial
            .as_ref()
            .and_then(|t| t["is_locked"].as_bool())
            .unwrap_or(false);
        let preset_name = self
            .presets
            .iter()
            .find(|pr| pr["id"].as_str() == Some(self.selected_preset_id.as_str()))
            .and_then(|pr| pr["name"].as_str())
            .unwrap_or("默认预设");
        let preset_short: String = if preset_name.chars().count() > 22 {
            format!("{}…", preset_name.chars().take(21).collect::<String>())
        } else {
            preset_name.to_owned()
        };

        let bd_head = div()
            .h(px(42.))
            .px(px(14.))
            .bg(c(p.surface_soft))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .min_w_0()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().font_bold().text_xs().text_color(c(p.ink)).child(step_label))
                    .child(micro_icon_badge(
                        if is_locked { "lock" } else { "circle-check" },
                        format!(
                            "{}{} 张预览图 · {} · {}",
                            if is_locked { "已锁定 · " } else { "" },
                            visuals.len(),
                            preset_short,
                            trial_dur
                        ),
                        if is_locked { p.ok } else { p.ink_secondary },
                        if is_locked { p.ok_soft } else { p.recess },
                        if is_locked { p.ok_border } else { p.border },
                    ))
                    .child(div().w(px(1.)).h(px(14.)).bg(c(p.border)))
                    .child(
                        div()
                            .h_flex()
                            .gap(px(3.))
                            .children([
                                (AuthorDockTab::Trial, "play", "实拍试跑"),
                                (AuthorDockTab::Slots, "plug", "插槽调参"),
                                (AuthorDockTab::Logs, "terminal", "运行日志"),
                            ]
                            .into_iter()
                            .map(|(tab, icon_name, lbl)| {
                                let act = self.dock_tab == tab;
                                let col = if act { p.accent } else { p.ink_muted };
                                div()
                                    .id(SharedString::from(format!("bd-tab-{lbl}")))
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(6.))
                                    .bg(c(if act { p.accent_soft } else { p.surface_soft }))
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(col))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.dock_tab = tab;
                                        this.prefs.author_logs_collapsed = false;
                                        cx.notify();
                                    }))
                                    .child(icon_label(icon_name, 12.0, col, lbl, 4.5))
                            })),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .h_flex()
                    .items_center()
                    .gap(px(5.))
                    .child(
                        Button::new("bd-run-down")
                            .xsmall()
                            .ghost()
                            .label("跑到终点")
                            .on_click(cx.listener(|this, _, _, cx| this.run_step_trial(true, cx))),
                    )
                    .child(
                        Button::new("bd-run-step")
                            .small()
                            .primary()
                            .label(if self.trial_running { "运行中…" } else { "▶ 按新预设重跑" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dock_tab = AuthorDockTab::Trial;
                                this.prefs.author_logs_collapsed = false;
                                this.run_step_trial(false, cx);
                            })),
                    )
                    .child(
                        Button::new("bd-inspect-btn")
                            .xsmall()
                            .ghost()
                            .label("节点解剖")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = AuthorModal::StepInspector {
                                    step_idx: this.selected_step_idx,
                                };
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("bd-code-btn")
                            .xsmall()
                            .ghost()
                            .label("源码")
                            .on_click(cx.listener(|this, _, _, cx| this.open_selected_step_code(cx))),
                    )
                    .child(
                        div()
                            .id("bd-h-tall")
                            .cursor_pointer()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(5.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefs.author_dock_height = (this.prefs.author_dock_height + 64.0).min(560.0);
                                this.prefs.author_logs_collapsed = false;
                                this.save_prefs();
                                cx.notify();
                            }))
                            .child(lucide_icon("chevron-up", 13.0, p.ink_secondary)),
                    )
                    .child(
                        div()
                            .id("bd-h-short")
                            .cursor_pointer()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(5.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefs.author_dock_height = (this.prefs.author_dock_height - 64.0).max(196.0);
                                this.save_prefs();
                                cx.notify();
                            }))
                            .child(lucide_icon("chevron-down", 13.0, p.ink_secondary)),
                    )
                    .child(
                        Button::new("bd-fold-btn")
                            .xsmall()
                            .ghost()
                            .label(if self.prefs.author_logs_collapsed { "展开" } else { "收起" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefs.author_logs_collapsed = !this.prefs.author_logs_collapsed;
                                this.save_prefs();
                                cx.notify();
                            })),
                    ),
            );

        let mut dock = div()
            .flex_shrink_0()
            .bg(c(p.surface))
            .border_t_1()
            .border_color(c(p.border_strong))
            .v_flex()
            .child(bd_head);

        if !self.prefs.author_logs_collapsed {
            let dock_h = self.prefs.author_dock_height.clamp(196.0, 560.0);
            let body = match self.dock_tab {
                AuthorDockTab::Trial => self.render_dock_trial_body(&visuals, trace_pretty, cx),
                AuthorDockTab::Slots => self.render_dock_slots_body(node.as_ref(), cx),
                AuthorDockTab::Logs => self.render_dock_logs_body(cx),
            };
            dock = dock.child(div().h(px(dock_h)).v_flex().child(body));
        }

        dock
    }

    fn render_dock_trial_body(
        &self,
        visuals: &[(String, String)],
        trace_pretty: String,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let active_img = visuals.get(self.selected_visual_idx).or_else(|| visuals.first());
        let cur_step_id = self
            .metro_nodes
            .get(self.selected_step_idx)
            .map(|n| n.id.as_str())
            .unwrap_or("");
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

        // 本步历史试跑列表（支持一键切换 & 设为对比基线）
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
        let has_compare_pair = (!cmp_visuals.is_empty() && !visuals.is_empty()) || visuals.len() >= 2;

        // 1. 顶部工具栏：图片标签 + 历史试跑切换 + 5 种预览模式（单图标注 / 并排对比 / 叠图对比 / 结构化追踪 / 人工接力）+ 全屏 + 转正锁定
        let toolbar = div()
            .px(px(14.))
            .py(px(7.))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(5.))
                    .children(visuals.iter().enumerate().map(|(vi, (k, _))| {
                        let act = vi == self.selected_visual_idx && self.preview_mode == PreviewMode::Single;
                        div()
                            .id(SharedString::from(format!("vis-tab-{vi}")))
                            .cursor_pointer()
                            .px(px(9.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(c(if act { p.accent } else { p.surface_soft }))
                            .border_1()
                            .border_color(c(if act { p.accent } else { p.border }))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(if act { 0xFFFFFF } else { p.ink_secondary }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_visual_idx = vi;
                                this.preview_mode = PreviewMode::Single;
                                this.bbox_draft = None;
                                cx.notify();
                            }))
                            .child(format!("{}. {k}", vi + 1))
                    }))
                    .when(!step_trials.is_empty(), |d| {
                        d.child(div().w(px(1.)).h(px(14.)).bg(c(p.border)))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("历史:"))
                            .children(step_trials.iter().take(5).enumerate().map(|(ti, tr)| {
                                let tid = tr["trial_id"]
                                    .as_str()
                                    .or_else(|| tr["id"].as_str())
                                    .unwrap_or("")
                                    .to_owned();
                                let locked = tr["is_locked"].as_bool().unwrap_or(false);
                                let act = tid == cur_tid;
                                let is_cmp = !cmp_tid.is_empty() && tid == cmp_tid;
                                let tid_open = tid.clone();
                                div()
                                    .id(SharedString::from(format!("hist-tr-{ti}")))
                                    .cursor_pointer()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .bg(c(if act { p.accent_soft } else if is_cmp { p.ok_soft } else { p.recess }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else if is_cmp { p.ok_border } else { p.border }))
                                    .text_xs()
                                    .text_color(c(if act { p.accent } else if is_cmp { p.ok } else { p.ink_secondary }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_trial_by_id(&tid_open, cx);
                                    }))
                                    .child(format!(
                                        "{}{tid}{}",
                                        if locked { "🔒" } else { "" },
                                        if is_cmp { " [基线]" } else { "" }
                                    ))
                            }))
                            .when(!cur_tid.is_empty(), |x| {
                                let tid_pin = cur_tid.clone();
                                x.child(
                                    Button::new("set-cmp-baseline")
                                        .xsmall()
                                        .ghost()
                                        .label("设为对比基线")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_current_trial_as_compare_baseline(cx);
                                            this.set_toast(format!("已将 {tid_pin} 设为并排/叠图对比基线"), cx);
                                        })),
                                )
                            })
                    }),
            )
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(5.))
                    .child(self.preview_mode_pill("pm-single", PreviewMode::Single, "单图标注", cx))
                    .when(has_compare_pair, |d| {
                        d.child(self.preview_mode_pill("pm-sbs", PreviewMode::SideBySide, "并排对比", cx))
                            .child(self.preview_mode_pill("pm-onion", PreviewMode::OnionSkin, "叠图对比", cx))
                    })
                    .child(self.preview_mode_pill("pm-trace", PreviewMode::Trace, "结构化追踪", cx))
                    .child(
                        div()
                            .id("pm-relay")
                            .cursor_pointer()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(c(if self.preview_mode == PreviewMode::HumanRelay { p.accent_soft } else { p.surface }))
                            .border_1()
                            .border_color(c(p.border))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(if self.preview_mode == PreviewMode::HumanRelay { p.accent } else { p.ink_secondary }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.load_human_relay_state(cx);
                                this.preview_mode = PreviewMode::HumanRelay;
                                cx.notify();
                            }))
                            .child("人工接力"),
                    )
                    .when_some(active_img.cloned(), |d, (lbl, path)| {
                        d.child(
                            div()
                                .id("stage-fullscreen-img")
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
                                    this.active_modal = AuthorModal::ImageFullscreen {
                                        title: lbl.clone(),
                                        path: path.clone(),
                                    };
                                    cx.notify();
                                }))
                                .child("⊡ 全屏看图"),
                        )
                    })
                    .child(
                        Button::new("stage-promote-btn")
                            .xsmall()
                            .primary()
                            .label(if is_locked { "🔒 已转正锁定" } else { "确认转正锁定" })
                            .on_click(cx.listener(|this, _, _, cx| this.promote_selected_trial(cx))),
                    ),
            );

        let content: AnyElement = match self.preview_mode {
            PreviewMode::Trace => self.render_structured_trace_view(&trace_pretty, cx),
            PreviewMode::HumanRelay => self.render_human_relay_view(cx),
            PreviewMode::SideBySide if has_compare_pair => {
                let (left_lbl, left_path, right_lbl, right_path) =
                    if let (Some((cl, cp)), Some((al, ap))) = (
                        cmp_visuals.get(self.selected_visual_idx).or_else(|| cmp_visuals.first()),
                        active_img,
                    ) {
                        (
                            format!("对比基线 ({cmp_tid}) · {cl}"),
                            cp.clone(),
                            format!("当前试跑 ({cur_tid}) · {al}"),
                            ap.clone(),
                        )
                    } else {
                        (
                            format!("图 1 · {}", visuals[0].0),
                            visuals[0].1.clone(),
                            format!("图 2 · {}", visuals[1].0),
                            visuals[1].1.clone(),
                        )
                    };
                div()
                    .flex_1()
                    .min_h_0()
                    .px(px(14.))
                    .py(px(8.))
                    .h_flex()
                    .gap(px(12.))
                    .children([(left_lbl, left_path), (right_lbl, right_path)].into_iter().enumerate().map(|(ci, (lbl, path))| {
                        let lf = lbl.clone();
                        let pf = path.clone();
                        div()
                            .id(SharedString::from(format!("sbs-card-{ci}")))
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .cursor_pointer()
                            .rounded(px(9.))
                            .bg(c(p.page))
                            .border_1()
                            .border_color(c(p.border))
                            .v_flex()
                            .overflow_hidden()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.active_modal = AuthorModal::ImageFullscreen {
                                    title: lf.clone(),
                                    path: pf.clone(),
                                };
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .px(px(10.))
                                    .py(px(4.))
                                    .bg(c(p.surface_soft))
                                    .border_b_1()
                                    .border_color(c(p.border))
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(p.ink_secondary))
                                    .child(lbl),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .p(px(6.))
                                    .child(img(PathBuf::from(&path)).w_full().h_full().object_fit(ObjectFit::Contain)),
                            )
                    }))
                    .into_any_element()
            }
            PreviewMode::OnionSkin if has_compare_pair => {
                let (base_lbl, base_path, top_lbl, top_path) =
                    if let (Some((_cl, cp)), Some((al, ap))) = (
                        cmp_visuals.get(self.selected_visual_idx).or_else(|| cmp_visuals.first()),
                        active_img,
                    ) {
                        (format!("底层基线 {cmp_tid}"), cp.clone(), format!("上层当前 {cur_tid} ({al})"), ap.clone())
                    } else {
                        (visuals[0].0.clone(), visuals[0].1.clone(), visuals[1].0.clone(), visuals[1].1.clone())
                    };
                let op_pct = (self.onion_opacity * 100.0).round() as i32;
                div()
                    .flex_1()
                    .min_h_0()
                    .px(px(14.))
                    .py(px(8.))
                    .v_flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(c(p.ink_secondary)).child(format!("叠图对比：{base_lbl} ⇄ {top_lbl}（上层透明度 {op_pct}%）")))
                            .child(
                                div().h_flex().gap(px(4.)).children(
                                    [(0.0_f32, "0%"), (0.25, "25%"), (0.5, "50%"), (0.75, "75%"), (1.0, "100%")]
                                        .into_iter()
                                        .map(|(v, lbl)| {
                                            let act = (self.onion_opacity - v).abs() < 0.05;
                                            div()
                                                .id(SharedString::from(format!("onion-{lbl}")))
                                                .cursor_pointer()
                                                .px(px(7.))
                                                .py(px(2.))
                                                .rounded(px(5.))
                                                .bg(c(if act { p.accent_soft } else { p.recess }))
                                                .border_1()
                                                .border_color(c(if act { p.accent_border } else { p.border }))
                                                .text_xs()
                                                .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.onion_opacity = v;
                                                    cx.notify();
                                                }))
                                                .child(lbl)
                                        }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .rounded(px(9.))
                            .bg(c(p.page))
                            .border_1()
                            .border_color(c(p.border))
                            .overflow_hidden()
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .p(px(6.))
                                    .child(img(PathBuf::from(&base_path)).w_full().h_full().object_fit(ObjectFit::Contain)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .p(px(6.))
                                    .opacity(self.onion_opacity)
                                    .child(img(PathBuf::from(&top_path)).w_full().h_full().object_fit(ObjectFit::Contain)),
                            ),
                    )
                    .into_any_element()
            }
            PreviewMode::Single | PreviewMode::SideBySide | PreviewMode::OnionSkin => {
                if let Some((lbl, path)) = active_img.cloned() {
                    let p_open = path.clone();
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

                    // 按真实图片宽高比计算 `ObjectFit::Contain` 有效显示矩形（扣除 6px 内边距与灰边留白），彻底消除 Bbox 偏移！
                    let box_w = self.bbox_canvas_size.0.max(240.0);
                    let box_h = self.bbox_canvas_size.1.max(140.0);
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
                        .rounded(px(9.))
                        .bg(c(p.page))
                        .border_1()
                        .border_color(c(p.border))
                        .overflow_hidden()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                if this.picker_mode {
                                    this.pick_target_for_ai(
                                        format!("实拍图 · {l_full}"),
                                        json!({"kind": "trial_media", "path": p_full}),
                                        cx,
                                    );
                                    return;
                                }
                                let mx = f32::from(ev.position.x);
                                let my = f32::from(ev.position.y);
                                this.bbox_dragging = true;
                                this.bbox_drag_start = (mx, my);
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
                            let rx = x0.min(x1);
                            let ry = y0.min(y1);
                            let rw = (x1 - x0).abs();
                            let rh = (y1 - y0).abs();
                            if rw > 0.02 && rh > 0.02 {
                                this.bbox_draft = Some(BboxRect { x: rx, y: ry, w: rw, h: rh });
                                cx.notify();
                            }
                        }))
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|this, _ev: &MouseUpEvent, _, cx| {
                                if this.bbox_dragging {
                                    this.bbox_dragging = false;
                                    cx.notify();
                                }
                            }),
                        )
                        // 轻量隐形测量层：捕获图片容器真实窗口坐标与尺寸，保证鼠标拖框 100% 像素对齐！
                        .child(
                            gpui_kit::canvas(
                                {
                                    let entity = cx.entity().downgrade();
                                    move |bounds: Bounds<Pixels>, _window, cx| {
                                        let ox = f32::from(bounds.origin.x);
                                        let oy = f32::from(bounds.origin.y);
                                        let w = f32::from(bounds.size.width);
                                        let h = f32::from(bounds.size.height);
                                        let _ = entity.update(cx, |this, _| {
                                            this.bbox_canvas_origin = (ox, oy);
                                            this.bbox_canvas_size = (w, h);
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
                                .child(img(PathBuf::from(&path)).w_full().h_full().object_fit(ObjectFit::Contain)),
                        );

                    // 回显已保存的批注矩形框（精准贴合原图有效显示区，排除灰边留白）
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
                                    .bg(rgba(0xEAB55A22))
                                    .child(
                                        div()
                                            .px(px(4.))
                                            .bg(c(p.warn))
                                            .text_color(c(0xFFFFFF))
                                            .text_xs()
                                            .child(format!("#{}", ai + 1)),
                                    ),
                            );
                        }
                    }

                    // 实时绘制用户刚拖出的选区框（精准贴合原图有效显示区）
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
                                .bg(rgba(0x5752CE28))
                                .child(
                                    div()
                                        .px(px(5.))
                                        .bg(c(p.accent))
                                        .text_color(c(0xFFFFFF))
                                        .text_xs()
                                        .child(format!(
                                            "选区 {:.0}%×{:.0}%",
                                            bb.w * 100.0,
                                            bb.h * 100.0
                                        )),
                                ),
                        );
                    }

                    let bbox_hint = if let Some(bb) = self.bbox_draft {
                        format!(
                            "已框选区域 ({:.0}%, {:.0}%) {:.0}%×{:.0}% — 输入意见提交即带精确坐标发给 AI",
                            bb.x * 100.0,
                            bb.y * 100.0,
                            bb.w * 100.0,
                            bb.h * 100.0
                        )
                    } else {
                        "在左侧图片上直接按住鼠标拖拽框选局部区域，或直接输入整图批注。".into()
                    };

                    div()
                        .flex_1()
                        .min_h_0()
                        .px(px(14.))
                        .py(px(8.))
                        .h_flex()
                        .gap(px(14.))
                        .child(img_stage)
                        .child(
                            div()
                                .w(px(330.))
                                .flex_shrink_0()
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
                                                .child(div().text_xs().font_semibold().text_color(c(p.ink)).child("实拍图框选批注"))
                                                .when(self.bbox_draft.is_some(), |d| {
                                                    d.child(
                                                        Button::new("clr-bbox-btn")
                                                            .xsmall()
                                                            .ghost()
                                                            .label("清框")
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.bbox_draft = None;
                                                                cx.notify();
                                                            })),
                                                    )
                                                }),
                                        )
                                        .child(div().text_xs().text_color(c(p.ink_muted)).child(bbox_hint))
                                        .child(Input::new(&self.annotation_input).small())
                                        .when(!saved_anns.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .max_h(px(78.))
                                                    .v_flex()
                                                    .gap(px(3.))
                                                    .children(saved_anns.iter().enumerate().map(|(ai, a)| {
                                                        let note = a["note"].as_str().unwrap_or("");
                                                        div()
                                                            .px(px(7.))
                                                            .py(px(3.))
                                                            .rounded(px(5.))
                                                            .bg(c(p.warn_soft))
                                                            .text_xs()
                                                            .text_color(c(p.warn))
                                                            .child(format!("#{} {note}", ai + 1))
                                                    }))
                                                    .overflow_y_scrollbar(),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .h_flex()
                                        .gap(px(6.))
                                        .child(
                                            Button::new("submit-ann-btn")
                                                .xsmall()
                                                .primary()
                                                .label("提交批注并附给 AI")
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.submit_trial_annotation(window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("reveal-trial-img")
                                                .xsmall()
                                                .ghost()
                                                .label("定位原文件")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.open_local_file_via_backend(p_open.clone(), true, cx);
                                                })),
                                        ),
                                ),
                        )
                        .into_any_element()
                } else {
                    self.render_structured_trace_view(&trace_pretty, cx)
                }
            }
        };

        div().size_full().v_flex().child(toolbar).child(content)
    }

    fn preview_mode_pill(
        &self,
        id: &'static str,
        mode: PreviewMode,
        lbl: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let act = self.preview_mode == mode;
        div()
            .id(id)
            .cursor_pointer()
            .px(px(8.))
            .py(px(3.))
            .rounded(px(6.))
            .bg(c(if act { p.accent_soft } else { p.surface }))
            .border_1()
            .border_color(c(if act { p.accent_border } else { p.border }))
            .text_xs()
            .font_semibold()
            .text_color(c(if act { p.accent } else { p.ink_secondary }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.preview_mode = mode;
                cx.notify();
            }))
            .child(lbl)
            .into_any_element()
    }

    /// 结构化试跑追踪视图（KPI 卡片 + data_trace 过滤/对比摘要 + 音视频播放卡 + 报错一键发给 AI + 原生可选中 JSON）
    fn render_structured_trace_view(&self, trace_pretty: &str, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let Some(ref tr) = self.selected_trial else {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(c(p.ink_muted))
                .child("本步尚无试跑快照，点右上角『▶ 按新预设重跑』即可立即运行并查看结构化追踪。")
                .into_any_element();
        };
        let tid = tr["trial_id"]
            .as_str()
            .or_else(|| tr["id"].as_str())
            .unwrap_or("trial")
            .to_owned();
        let ok = tr["ok"].as_bool().unwrap_or(true);
        let dur_ms = tr["elapsed_ms"]
            .as_u64()
            .or_else(|| tr["duration_ms"].as_u64())
            .unwrap_or(0);
        let err_msg = tr["error_message"]
            .as_str()
            .or_else(|| tr["error"]["message"].as_str())
            .unwrap_or("")
            .to_owned();
        let stderr_tail = tr["stderr_tail"]
            .as_str()
            .or_else(|| tr["stderr"].as_str())
            .unwrap_or("")
            .to_owned();
        let av_media = extract_trial_av_media(tr);

        // 提取结构化 KPI 与 data_trace 摘要
        let primary = extract_primary_step_output(tr);
        let mut kpi_chips: Vec<(String, String)> = Vec::new();
        if let Some(obj) = primary.and_then(Value::as_object) {
            for (k, v) in obj {
                if k == "data_trace" || k.ends_with("_path") {
                    continue;
                }
                let val_s = match v {
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => if *b { "是".into() } else { "否".into() },
                    Value::String(s) if s.chars().count() <= 42 && !s.contains('\n') => s.clone(),
                    Value::Array(a) => format!("{} 项", a.len()),
                    _ => continue,
                };
                if kpi_chips.len() < 8 {
                    kpi_chips.push((k.clone(), val_s));
                }
            }
        }
        let dt_val = primary
            .and_then(|o| o.get("data_trace"))
            .or_else(|| tr.get("data_trace"));
        let dt_stages: Vec<Value> = dt_val
            .and_then(|d| d["stages"].as_array().or_else(|| d.as_array()))
            .cloned()
            .unwrap_or_default();

        let err_for_ai = format!(
            "步骤试跑 `{tid}` 失败，请帮我排查修复。\n错误信息：{err_msg}\nstderr：\n{stderr_tail}"
        );
        let json_copy = if trace_pretty.is_empty() {
            serde_json::to_string_pretty(tr).unwrap_or_default()
        } else {
            trace_pretty.to_owned()
        };
        let json_copy_btn = json_copy.clone();

        div()
            .flex_1()
            .min_h_0()
            .px(px(14.))
            .py(px(8.))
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
                            .child(micro_badge(
                                if ok {
                                    format!("✓ {tid} 结构化试跑成功")
                                } else {
                                    format!("⚠ {tid} 试跑失败")
                                },
                                if ok { p.ok } else { p.err },
                                if ok { p.ok_soft } else { p.err_soft },
                                if ok { p.ok_border } else { p.err_border },
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_muted))
                                    .child(format!("耗时 {}", format_duration_ms(dur_ms))),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap(px(6.))
                            .when(!ok, |d| {
                                d.child(
                                    Button::new("trial-err-ai-fix")
                                        .xsmall()
                                        .primary()
                                        .label("🛠 发给 AI 排查修复")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.prefs.author_agent_open = true;
                                            this.save_prefs();
                                            this.send_agent_prompt(Some(err_for_ai.clone()), window, cx);
                                        })),
                                )
                            })
                            .child(
                                Button::new("trial-copy-json")
                                    .xsmall()
                                    .ghost()
                                    .label("复制 JSON")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_text(json_copy_btn.clone(), "试跑 JSON", cx);
                                    })),
                            ),
                    ),
            )
            .when(!ok && (!err_msg.is_empty() || !stderr_tail.is_empty()), |d| {
                d.child(
                    div()
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(c(p.err_soft))
                        .border_1()
                        .border_color(c(p.err_border))
                        .v_flex()
                        .gap(px(4.))
                        .child(div().text_xs().font_semibold().text_color(c(p.err)).child(err_msg))
                        .when(!stderr_tail.is_empty(), |x| {
                            x.child(selectable_code_block(
                                SharedString::from(format!("tr-stderr-{tid}")),
                                "text",
                                &stderr_tail,
                            ))
                        }),
                )
            })
            .when(!av_media.is_empty(), |d| {
                d.child(div().h_flex().flex_wrap().gap(px(8.)).children(
                    av_media.into_iter().enumerate().map(|(ai, (lbl, path, kind))| {
                        let p_play = path.clone();
                        let p_rev = path.clone();
                        div()
                            .px(px(10.))
                            .py(px(6.))
                            .rounded(px(7.))
                            .bg(c(p.surface_soft))
                            .border_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(micro_badge(kind.to_uppercase(), p.accent, p.accent_soft, p.accent_border))
                            .child(div().text_xs().font_semibold().child(lbl))
                            .child(
                                Button::new(SharedString::from(format!("tr-av-play-{ai}")))
                                    .xsmall()
                                    .primary()
                                    .label("▶ 播放")
                                    .on_click(move |_, _, _| open_file_in_os(&p_play)),
                            )
                            .child(
                                Button::new(SharedString::from(format!("tr-av-rev-{ai}")))
                                    .xsmall()
                                    .ghost()
                                    .label("定位")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_local_file_via_backend(p_rev.clone(), true, cx);
                                    })),
                            )
                    }),
                ))
            })
            .when(!kpi_chips.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap(px(6.)).children(
                    kpi_chips.into_iter().map(|(k, v)| {
                        div()
                            .px(px(9.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(c(p.rail))
                            .border_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .gap(px(5.))
                            .text_xs()
                            .child(div().text_color(c(p.ink_muted)).child(k))
                            .child(div().font_semibold().text_color(c(p.ink)).child(v))
                    }),
                ))
            })
            .when(!dt_stages.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap(px(8.)).children(
                    dt_stages.into_iter().take(6).map(|st| {
                        let title = st["title"]
                            .as_str()
                            .or_else(|| st["label"].as_str())
                            .unwrap_or("数据漏斗")
                            .to_owned();
                        let kept = st["kept"].as_array().map(|a| a.len()).or_else(|| st["kept_count"].as_u64().map(|x| x as usize));
                        let dropped = st["dropped"].as_array().map(|a| a.len()).or_else(|| st["dropped_count"].as_u64().map(|x| x as usize));
                        let summary = st["summary"].as_str().unwrap_or("").to_owned();
                        div()
                            .p(px(8.))
                            .rounded(px(7.))
                            .bg(c(p.surface_soft))
                            .border_1()
                            .border_color(c(p.border))
                            .v_flex()
                            .gap(px(3.))
                            .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(title))
                            .when(kept.is_some() || dropped.is_some(), |x| {
                                x.child(
                                    div()
                                        .h_flex()
                                        .gap(px(6.))
                                        .when_some(kept, |r, k| r.child(micro_badge(format!("保留 {k}"), p.ok, p.ok_soft, p.ok_border)))
                                        .when_some(dropped, |r, dr| r.child(micro_badge(format!("剔除 {dr}"), p.warn, p.warn_soft, p.warn_border))),
                                )
                            })
                            .when(!summary.is_empty(), |x| {
                                x.child(div().text_xs().text_color(c(p.ink_muted)).child(summary))
                            })
                    }),
                ))
            })
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(c(p.page))
                    .border_1()
                    .border_color(c(p.border))
                    .child(selectable_code_block(
                        SharedString::from(format!("tr-json-{tid}")),
                        "json",
                        &json_copy,
                    )),
            )
            .overflow_y_scrollbar()
            .into_any_element()
    }

    /// 完整人工接力工作台（支持扫描本机 Downloads、一键填入、原生文件上传、批准锁定、打回微调给 AI、清空槽位）
    fn render_human_relay_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let step_id = self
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
        let downloads = self.relay_downloads.clone();

        let mut item_ids: Vec<String> = items_map.keys().cloned().collect();
        if item_ids.is_empty() {
            item_ids.push("slot_1".into());
        }

        div()
            .flex_1()
            .min_h_0()
            .px(px(14.))
            .py(px(8.))
            .v_flex()
            .gap(px(8.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .h_flex()
                            .gap(px(6.))
                            .child(
                                Button::new("relay-scan-btn")
                                    .xsmall()
                                    .primary()
                                    .label("扫描本机 Downloads 候选素材")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.scan_relay_downloads(cx);
                                    })),
                            )
                            .child(
                                Button::new("relay-refresh-btn")
                                    .xsmall()
                                    .ghost()
                                    .label("刷新接力槽")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.load_human_relay_state(cx);
                                    })),
                            ),
                    )
                    .child(
                        Button::new("relay-continue-btn")
                            .xsmall()
                            .primary()
                            .label("✓ 素材齐了，继续往下跑")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_step_trial(true, cx);
                            })),
                    ),
            )
            .when(!downloads.is_empty(), |d| {
                let first_slot = item_ids.first().cloned().unwrap_or_else(|| "slot_1".into());
                d.child(
                    div()
                        .p(px(8.))
                        .rounded(px(8.))
                        .bg(c(p.rail))
                        .border_1()
                        .border_color(c(p.border))
                        .v_flex()
                        .gap(px(5.))
                        .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child(format!("Downloads 最近媒体候选（点一键填入 {first_slot}）")))
                        .child(div().flex().flex_wrap().gap(px(5.)).children(
                            downloads.iter().take(8).enumerate().map(|(di, dl)| {
                                let fname = dl["file_name"]
                                    .as_str()
                                    .or_else(|| dl["name"].as_str())
                                    .unwrap_or("file")
                                    .to_owned();
                                let fpath = dl["abs_path"]
                                    .as_str()
                                    .or_else(|| dl["path"].as_str())
                                    .unwrap_or("")
                                    .to_owned();
                                let sid_c = step_id.clone();
                                let slot_c = first_slot.clone();
                                Button::new(SharedString::from(format!("dl-fill-{di}")))
                                    .xsmall()
                                    .ghost()
                                    .label(format!("+ {fname}"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.submit_relay_item_path(
                                            sid_c.clone(),
                                            slot_c.clone(),
                                            fpath.clone(),
                                            cx,
                                        );
                                    }))
                            }),
                        )),
                )
            })
            .children(item_ids.into_iter().enumerate().map(|(ii, iid)| {
                let entry = items_map.get(&iid).cloned().unwrap_or(Value::Null);
                let st = entry["status"].as_str().unwrap_or("pending").to_owned();
                let fpath = entry["file_path"].as_str().unwrap_or("").to_owned();
                let orig = entry["orig_name"].as_str().unwrap_or(&fpath).to_owned();
                let sid_u = step_id.clone();
                let sid_a = step_id.clone();
                let sid_t = step_id.clone();
                let sid_c = step_id.clone();
                let iid_u = iid.clone();
                let iid_a = iid.clone();
                let iid_t = iid.clone();
                let iid_c = iid.clone();
                let is_img = {
                    let low = fpath.to_ascii_lowercase();
                    (low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".webp"))
                        && std::path::Path::new(&fpath).is_file()
                };

                div()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(c(p.surface_soft))
                    .border_1()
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
                            .when(is_img, |x| {
                                x.child(
                                    div()
                                        .w(px(52.))
                                        .h(px(40.))
                                        .rounded(px(5.))
                                        .overflow_hidden()
                                        .bg(c(p.gallery_frame))
                                        .child(img(PathBuf::from(&fpath)).w_full().h_full().object_fit(ObjectFit::Cover)),
                                )
                            })
                            .child(
                                div()
                                    .v_flex()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(div().text_xs().font_semibold().child(iid))
                                            .child(micro_badge(
                                                st.clone(),
                                                if st == "approved" { p.ok } else if st == "needs_tweak" { p.err } else { p.warn },
                                                if st == "approved" { p.ok_soft } else if st == "needs_tweak" { p.err_soft } else { p.warn_soft },
                                                if st == "approved" { p.ok_border } else if st == "needs_tweak" { p.err_border } else { p.warn_border },
                                            )),
                                    )
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child(if orig.is_empty() {
                                        "尚未上传素材".into()
                                    } else {
                                        orig
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap(px(5.))
                            .child(
                                Button::new(SharedString::from(format!("rl-up-{ii}")))
                                    .xsmall()
                                    .primary()
                                    .label("上传本地文件")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.upload_relay_item_from_disk(sid_u.clone(), iid_u.clone(), cx);
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("rl-ok-{ii}")))
                                    .xsmall()
                                    .ghost()
                                    .label("确认通过")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mutate_relay_item_status(sid_a.clone(), iid_a.clone(), "approved", "", cx);
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("rl-twk-{ii}")))
                                    .xsmall()
                                    .ghost()
                                    .label("↺ 不满意打回")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mutate_relay_item_status(sid_t.clone(), iid_t.clone(), "needs_tweak", "需要重新生成或调整构图", cx);
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("rl-clr-{ii}")))
                                    .xsmall()
                                    .ghost()
                                    .label("清空")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.clear_relay_item(sid_c.clone(), iid_c.clone(), cx);
                                    })),
                            ),
                    )
            }))
            .overflow_y_scrollbar()
            .into_any_element()
    }

    /// 「可换什么一眼清」升级版插槽调参页：
    /// 1) 清晰区分「当前步可换插槽」与「全卡带所有插槽」；
    /// 2) 枚举型插槽直接平铺全部可换选项胶囊（无需先点开下拉框盲猜能换成什么）；
    /// 3) 完整展示 `slots.json` 声明的文件/目录级可替换配置槽（含现有模板 items、字段约束、一键查看配置、一键让 AI 扩充）！
    fn render_dock_slots_body(
        &self,
        node: Option<&crate::contract::MetroStepNode>,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let input_meta = self.xray_json.as_ref().and_then(|x| x["input_meta"].as_object());
        let card_entry = self
            .catalog_cards
            .iter()
            .find(|c| c["id"].as_str() == Some(self.selected_card_id.as_str()));

        let step_bound_keys: Vec<String> = node
            .map(|n| n.bound_input_keys.clone())
            .unwrap_or_default();
        let step_label = node.map(|n| n.label.clone()).unwrap_or_else(|| "当前步骤".into());
        let step_id = node.map(|n| n.id.clone()).unwrap_or_default();

        let all_keys: Vec<String> = {
            let mut ks = step_bound_keys.clone();
            for k in self.effective_inputs.keys() {
                if !ks.contains(k) {
                    ks.push(k.clone());
                }
            }
            ks
        };
        let visible_keys: Vec<String> = if self.slots_only_selected_step && !step_bound_keys.is_empty() {
            step_bound_keys.clone()
        } else {
            all_keys.clone()
        };

        // 读取 `xray_json["slots"]` 中的真实文件/目录级可替换插槽（如词库、规则表、模板目录等）
        let step_slot_ids: Vec<String> = self
            .xray_json
            .as_ref()
            .and_then(|x| x["steps"][&step_id]["slot_ids"].as_array())
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default();
        let file_slots: Vec<Value> = self
            .xray_json
            .as_ref()
            .and_then(|x| x["slots"].as_array())
            .cloned()
            .unwrap_or_default();

        let header_bar = div()
            .px(px(14.))
            .pt(px(10.))
            .pb(px(6.))
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(c(p.ink))
                            .child(format!(
                                "🔌 {} · 本步绑定 {} 个入参 / 全卡带 {} 个入参 · {} 个文件配置槽",
                                step_label,
                                step_bound_keys.len(),
                                all_keys.len(),
                                file_slots.len()
                            )),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .gap(px(4.))
                    .children([
                        (true, "target", format!("仅看本步 ({})", step_bound_keys.len())),
                        (false, "layers", format!("全部插槽 ({})", all_keys.len())),
                    ]
                    .into_iter()
                    .map(|(only_step, icon_name, lbl)| {
                        let act = self.slots_only_selected_step == only_step;
                        let col = if act { p.accent } else { p.ink_secondary };
                        div()
                            .id(SharedString::from(format!("slot-scope-{only_step}")))
                            .cursor_pointer()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(c(if act { p.accent_soft } else { p.surface_soft }))
                            .border_1()
                            .border_color(c(if act { p.accent_border } else { p.border }))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(col))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.slots_only_selected_step = only_step;
                                cx.notify();
                            }))
                            .child(icon_label(icon_name, 11.5, col, lbl, 4.0))
                    })),
            );

        let grid = div()
            .px(px(14.))
            .py(px(8.))
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .children(visible_keys.into_iter().map(|key| {
                let cur = self
                    .effective_inputs
                    .get(&key)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let meta_obj = input_meta.and_then(|m| m.get(&key));
                let human_lbl = meta_obj
                    .and_then(|im| im["label"].as_str())
                    .map(|s| s.split('（').next().unwrap_or(s).trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| key.clone());
                let desc = meta_obj
                    .and_then(|im| im["description"].as_str())
                    .unwrap_or("")
                    .to_owned();
                let is_bound_cur = step_bound_keys.contains(&key);
                let is_hl = self.highlighted_slot_key.as_deref() == Some(key.as_str());
                let consumers: Vec<String> = self
                    .shared_arcs
                    .iter()
                    .find(|a| a.input_key == key)
                    .map(|a| a.step_indices.iter().map(|i| format!("{:02}", i + 1)).collect())
                    .unwrap_or_default();
                let choices: Vec<String> = card_entry
                    .and_then(|c| c["inputs"].as_array())
                    .and_then(|a| a.iter().find(|i| i["key"].as_str() == Some(key.as_str())))
                    .and_then(|i| i["choices"].as_array())
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                    .unwrap_or_default();
                let is_kw = choices.is_empty()
                    && (key.contains("keyword") || key.contains("tags") || cur.contains(',') || cur.contains('，'));
                let card_bd = if is_hl {
                    p.accent
                } else if is_bound_cur {
                    p.accent_border
                } else {
                    p.border
                };

                if is_kw {
                    let tags = parse_keyword_tags(&cur);
                    let key_add = key.clone();
                    let kw_ent = self
                        .kw_inputs
                        .get(&key)
                        .unwrap_or(&self.new_kw_input)
                        .clone();
                    let kw_ent_add = kw_ent.clone();
                    let key_ai = key.clone();
                    let lbl_ai = human_lbl.clone();
                    div()
                        .w(px(460.))
                        .p(px(10.))
                        .rounded(px(9.))
                        .bg(c(p.surface_soft))
                        .border_1()
                        .border_color(c(card_bd))
                        .v_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(format!("{human_lbl} ({key})")))
                                .child(
                                    div()
                                        .h_flex()
                                        .gap(px(4.))
                                        .child(micro_badge("可自由增删词条", p.ok, p.ok_soft, p.ok_border))
                                        .when(!consumers.is_empty(), |d| {
                                            d.child(micro_badge(
                                                format!("联动 {}", consumers.join("·")),
                                                p.accent,
                                                p.accent_soft,
                                                p.accent_border,
                                            ))
                                        }),
                                ),
                        )
                        .when(!desc.is_empty(), |d| {
                            d.child(div().text_xs().text_color(c(p.ink_muted)).child(desc))
                        })
                        .child(div().flex().flex_wrap().gap(px(5.)).children(
                            tags.into_iter().enumerate().map(|(ti, tag)| {
                                let k_rm = key.clone();
                                let t_rm = tag.clone();
                                div()
                                    .id(SharedString::from(format!("dkw-{key}-{ti}")))
                                    .cursor_pointer()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(c(p.surface))
                                    .border_1()
                                    .border_color(c(p.border_strong))
                                    .h_flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .text_xs()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.mutate_keyword_slot(&k_rm, Some(&t_rm), None, window, cx);
                                    }))
                                    .child(tag)
                                    .child(div().text_color(c(p.ink_muted)).child("×"))
                            }),
                        ))
                        .child(
                            div()
                                .h_flex()
                                .gap(px(6.))
                                .child(div().flex_1().child(Input::new(&kw_ent).small()))
                                .child(
                                    Button::new(SharedString::from(format!("dkw-add-{key}")))
                                        .xsmall()
                                        .primary()
                                        .label("+ 新增")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            let v = kw_ent_add.read(cx).value().trim().to_owned();
                                            if !v.is_empty() {
                                                this.mutate_keyword_slot(&key_add, None, Some(&v), window, cx);
                                                kw_ent_add.update(cx, |s, cx| s.set_value("", window, cx));
                                            }
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("dkw-ai-{key}")))
                                        .xsmall()
                                        .ghost()
                                        .label("🎯 让AI推荐")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.pick_target_for_ai(
                                                format!("词库插槽 · {lbl_ai} ({key_ai})"),
                                                json!({"kind": "slot", "input_key": key_ai}),
                                                cx,
                                            );
                                        })),
                                ),
                        )
                        .into_any_element()
                } else if !choices.is_empty() {
                    // 枚举插槽默认直接平铺前 6 个可换选项，0 次额外点击一眼看清“可换成什么”！
                    let total_opts = choices.len();
                    let show_all = self.open_enum_slot.as_deref() == Some(key.as_str()) || total_opts <= 6;
                    let visible_choices: Vec<String> = if show_all {
                        choices.clone()
                    } else {
                        choices.iter().take(6).cloned().collect()
                    };
                    let key_toggle = key.clone();
                    let key_ai = key.clone();
                    let lbl_ai = human_lbl.clone();

                    div()
                        .w(px(460.))
                        .p(px(10.))
                        .rounded(px(9.))
                        .bg(c(p.surface_soft))
                        .border_1()
                        .border_color(c(card_bd))
                        .v_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(format!("{human_lbl} ({key})")))
                                .child(
                                    div()
                                        .h_flex()
                                        .gap(px(4.))
                                        .child(micro_badge(
                                            format!("可换 {total_opts} 项"),
                                            p.accent,
                                            p.accent_soft,
                                            p.accent_border,
                                        ))
                                        .when(!consumers.is_empty(), |d| {
                                            d.child(micro_badge(
                                                format!("联动 {}", consumers.join("·")),
                                                p.info,
                                                p.info_soft,
                                                p.border,
                                            ))
                                        }),
                                ),
                        )
                        .when(!desc.is_empty(), |d| {
                            d.child(div().text_xs().text_color(c(p.ink_muted)).child(desc))
                        })
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(5.))
                                .children(visible_choices.into_iter().enumerate().map(|(ci, ch)| {
                                    let sel = ch == cur;
                                    let clbl = meta_obj
                                        .and_then(|im| im["choice_labels"][&ch].as_str())
                                        .map(|s| s.split('（').next().unwrap_or(s).trim().to_owned())
                                        .unwrap_or_else(|| ch.clone());
                                    let k_pick = key.clone();
                                    div()
                                        .id(SharedString::from(format!("dslot-opt-{key}-{ci}")))
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(4.))
                                        .rounded(px(6.))
                                        .bg(c(if sel { p.accent } else { p.surface }))
                                        .border_1()
                                        .border_color(c(if sel { p.accent } else { p.border_strong }))
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(c(if sel { 0xFFFFFF } else { p.ink }))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.set_slot_scalar(&k_pick, ch.clone(), window, cx);
                                        }))
                                        .child(if sel { format!("✓ {clbl}") } else { clbl })
                                })),
                        )
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .when(total_opts > 6, |d| {
                                            d.child(
                                                Button::new(SharedString::from(format!("dslot-more-{key}")))
                                                    .xsmall()
                                                    .ghost()
                                                    .label(if show_all {
                                                        "收起部分选项 ▴".into()
                                                    } else {
                                                        format!("展开其余 {} 个可换项 ▾", total_opts - 6)
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if this.open_enum_slot.as_deref() == Some(key_toggle.as_str()) {
                                                            this.open_enum_slot = None;
                                                        } else {
                                                            this.open_enum_slot = Some(key_toggle.clone());
                                                        }
                                                        cx.notify();
                                                    })),
                                            )
                                        }),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("dslot-ai-{key}")))
                                        .xsmall()
                                        .ghost()
                                        .label("🎯 让AI新增选项")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.pick_target_for_ai(
                                                format!("枚举插槽 · {lbl_ai} ({key_ai})"),
                                                json!({"kind": "slot", "input_key": key_ai}),
                                                cx,
                                            );
                                        })),
                                ),
                        )
                        .into_any_element()
                } else {
                    let mut box_el = div()
                        .w(px(300.))
                        .p(px(10.))
                        .rounded(px(9.))
                        .bg(c(p.surface_soft))
                        .border_1()
                        .border_color(c(card_bd))
                        .v_flex()
                        .gap(px(5.))
                        .child(
                            div()
                                .h_flex()
                                .justify_between()
                                .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(format!("{human_lbl} ({key})")))
                                .child(micro_badge("自由文本/URL", p.ink_secondary, p.surface, p.border)),
                        )
                        .when(!desc.is_empty(), |d| {
                            d.child(div().text_xs().text_color(c(p.ink_muted)).child(desc))
                        });
                    if let Some(ent) = self.slot_inputs.get(&key) {
                        box_el = box_el.child(Input::new(ent).small());
                    } else {
                        box_el = box_el.child(div().text_xs().text_color(c(p.ink_secondary)).child(cur));
                    }
                    box_el.into_any_element()
                }
            }));

        // 区块 2：文件/目录级可替换配置槽（来自 slots.json / xray_json["slots"]）
        let file_slots_section = if file_slots.is_empty() {
            div()
        } else {
            div()
                .px(px(14.))
                .pb(px(16.))
                .pt(px(6.))
                .v_flex()
                .gap(px(8.))
                .child(
                    div()
                        .pt(px(8.))
                        .border_t_1()
                        .border_color(c(p.border))
                        .text_xs()
                        .font_semibold()
                        .text_color(c(p.ink))
                        .child(icon_label(
                            "box",
                            13.0,
                            p.accent,
                            format!("可替换配置 / 规则 / 模板槽（来自 slots.json · 共 {} 个）", file_slots.len()),
                            5.0,
                        )),
                )
                .child(div().flex().flex_wrap().gap(px(10.)).children(
                    file_slots.into_iter().enumerate().map(|(si, sl)| {
                        let sl_id = sl["id"].as_str().unwrap_or("").to_owned();
                        let sl_title = sl["title"].as_str().unwrap_or(&sl_id).to_owned();
                        let sl_desc = sl["description"].as_str().unwrap_or("").to_owned();
                        let sl_file = sl["file"].as_str().unwrap_or("").to_owned();
                        let sl_dir = sl["dir"].as_str().unwrap_or("").to_owned();
                        let sl_kind = sl["kind"].as_str().unwrap_or("json").to_owned();
                        let is_for_step = step_slot_ids.contains(&sl_id);
                        let items: Vec<String> = sl["items"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|x| {
                                        x["id"]
                                            .as_str()
                                            .or_else(|| x["name"].as_str())
                                            .or_else(|| x["file"].as_str())
                                            .map(str::to_owned)
                                    })
                                    .take(8)
                                    .collect()
                            })
                            .unwrap_or_default();
                        let req_keys: Vec<String> = sl["required_keys"]
                            .as_array()
                            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).take(6).collect())
                            .unwrap_or_default();
                        let f_open = sl_file.clone();
                        let t_open = sl_title.clone();
                        let sid_open = if step_id.is_empty() { None } else { Some(step_id.clone()) };
                        let sl_id_ai = sl_id.clone();
                        let sl_title_ai = sl_title.clone();

                        div()
                            .w(px(440.))
                            .p(px(10.))
                            .rounded(px(9.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(if is_for_step { p.accent_border } else { p.border }))
                            .v_flex()
                            .gap(px(5.))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.))
                                    .child(div().flex_1().min_w_0().text_xs().font_bold().text_color(c(p.ink)).child(sl_title))
                                    .child(
                                        div()
                                            .h_flex()
                                            .gap(px(4.))
                                            .when(is_for_step, |d| {
                                                d.child(micro_badge("本步使用", p.accent, p.accent_soft, p.accent_border))
                                            })
                                            .child(micro_badge(sl_kind, p.ink_secondary, p.rail, p.border)),
                                    ),
                            )
                            .when(!sl_desc.is_empty(), |d| {
                                d.child(div().text_xs().text_color(c(p.ink_secondary)).child(sl_desc))
                            })
                            .when(!sl_file.is_empty() || !sl_dir.is_empty(), |d| {
                                let loc = if !sl_file.is_empty() { sl_file.clone() } else { sl_dir };
                                d.child(div().text_xs().text_color(c(p.ink_muted)).child(format!("路径：{loc}")))
                            })
                            .when(!items.is_empty(), |d| {
                                d.child(
                                    div()
                                        .h_flex()
                                        .flex_wrap()
                                        .gap(px(4.))
                                        .child(div().text_xs().text_color(c(p.ink_muted)).child("现成可换项:"))
                                        .children(items.into_iter().map(|it| {
                                            micro_badge(it, p.ok, p.ok_soft, p.ok_border)
                                        })),
                                )
                            })
                            .when(!req_keys.is_empty(), |d| {
                                d.child(
                                    div()
                                        .h_flex()
                                        .flex_wrap()
                                        .gap(px(4.))
                                        .child(div().text_xs().text_color(c(p.ink_muted)).child("必填规范键:"))
                                        .children(req_keys.into_iter().map(|rk| {
                                            micro_badge(rk, p.ink_secondary, p.recess, p.border)
                                        })),
                                )
                            })
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(6.))
                                    .when(!f_open.is_empty(), |d| {
                                        d.child(
                                            Button::new(SharedString::from(format!("fslot-open-{si}")))
                                                .xsmall()
                                                .ghost()
                                                .label("📄 查看配置文件")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.open_card_code_file(
                                                        f_open.clone(),
                                                        format!("配置槽 · {t_open}"),
                                                        sid_open.clone(),
                                                        None,
                                                        None,
                                                        None,
                                                        cx,
                                                    );
                                                })),
                                        )
                                    })
                                    .child(
                                        Button::new(SharedString::from(format!("fslot-ai-{si}")))
                                            .xsmall()
                                            .ghost()
                                            .label("🎯 让 AI 扩充/修改此槽")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.pick_target_for_ai(
                                                    format!("文件配置槽 · {sl_title_ai} ({sl_id_ai})"),
                                                    json!({"kind": "file_slot", "slot_id": sl_id_ai}),
                                                    cx,
                                                );
                                            })),
                                    ),
                            )
                    }),
                ))
        };

        div().size_full().child(
            div()
                .v_flex()
                .child(header_bar)
                .child(grid)
                .child(file_slots_section)
                .overflow_y_scrollbar(),
        )
    }

    fn render_dock_logs_body(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let selected_sid = self
            .metro_nodes
            .get(self.selected_step_idx)
            .map(|n| n.id.clone())
            .unwrap_or_default();

        let filtered: Vec<&AuthorLogEntry> = self
            .logs
            .iter()
            .filter(|e| {
                if self.log_only_selected_step && !selected_sid.is_empty() && e.step_id != selected_sid {
                    return false;
                }
                match self.log_filter {
                    AuthorLogFilter::All => true,
                    AuthorLogFilter::Info => matches!(e.level, AuthorLogLevel::Info | AuthorLogLevel::Ok),
                    AuthorLogFilter::Warn => matches!(e.level, AuthorLogLevel::Warn),
                    AuthorLogFilter::Err => matches!(e.level, AuthorLogLevel::Err),
                }
            })
            .collect();

        let copy_dump = filtered
            .iter()
            .map(|e| format!("[{}] [{}] {}", e.time, e.step_id, e.message))
            .collect::<Vec<_>>()
            .join("\n");

        div()
            .size_full()
            .v_flex()
            .child(
                div()
                    .px(px(14.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .child(status_dot(if self.trial_running { p.accent } else { p.ok }))
                            .children(
                                [
                                    (AuthorLogFilter::All, "全部"),
                                    (AuthorLogFilter::Info, "INFO"),
                                    (AuthorLogFilter::Warn, "WARN"),
                                    (AuthorLogFilter::Err, "ERR"),
                                ]
                                .into_iter()
                                .map(|(f, lbl)| {
                                    let act = self.log_filter == f;
                                    div()
                                        .id(SharedString::from(format!("alog-f-{lbl}")))
                                        .cursor_pointer()
                                        .px(px(7.))
                                        .py(px(2.))
                                        .rounded(px(5.))
                                        .bg(c(if act { p.accent_soft } else { p.surface }))
                                        .text_xs()
                                        .text_color(c(if act { p.accent } else { p.ink_muted }))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.log_filter = f;
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                }),
                            )
                            .child(
                                div()
                                    .id("alog-only-step")
                                    .cursor_pointer()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .text_xs()
                                    .text_color(c(if self.log_only_selected_step { p.accent } else { p.ink_muted }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.log_only_selected_step = !this.log_only_selected_step;
                                        cx.notify();
                                    }))
                                    .child(if self.log_only_selected_step { "☑ 仅看选中步骤" } else { "☐ 仅看选中步骤" }),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap(px(4.))
                            .child(
                                Button::new("alog-clear")
                                    .xsmall()
                                    .ghost()
                                    .label("清空")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.logs.clear();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("alog-copy")
                                    .xsmall()
                                    .ghost()
                                    .label("复制")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_text(copy_dump.clone(), "运行日志", cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px(px(14.))
                    .py(px(8.))
                    .v_flex()
                    .gap(px(4.))
                    .children(filtered.into_iter().rev().take(80).rev().map(|e| {
                        let (lvl_txt, lvl_col) = match e.level {
                            AuthorLogLevel::Ok => ("OK", p.ok),
                            AuthorLogLevel::Warn => ("WARN", p.warn),
                            AuthorLogLevel::Err => ("ERR", p.err),
                            AuthorLogLevel::Info => ("INFO", p.info),
                        };
                        div()
                            .h_flex()
                            .gap(px(10.))
                            .text_xs()
                            .child(div().text_color(c(p.ink_muted)).child(format!("[{}]", e.time)))
                            .child(div().w(px(36.)).font_semibold().text_color(c(lvl_col)).child(lvl_txt))
                            .child(div().w(px(164.)).flex_shrink_0().text_color(c(p.accent)).child(format!("[{}]", e.step_id)))
                            .child(div().flex_1().min_w_0().text_color(c(p.ink)).child(e.message.clone()))
                    }))
                    .overflow_y_scrollbar(),
            )
    }
}
