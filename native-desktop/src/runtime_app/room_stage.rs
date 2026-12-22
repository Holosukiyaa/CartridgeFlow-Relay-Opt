//! 1:1 严格对齐 `运行台.zip/src/views/Room.tsx` + `RoomTabs.tsx (OutputsTab)` + `AIDrawer.tsx (本房管家)`。
//! 全部数据严格绑定真实后端契约：`detail["memory"]["rounds"]`、`detail["steward_state"]`、`detail["latest_briefing"]`、
//! 以及从 `self.catalog_cards` 精确检索的 `card["presets"]` / `card["steps"]`。

use crate::runtime_app::RuntimeDeskApp;
use crate::runtime_app::state::*;
use crate::theme::c;
use crate::ui_kit::{btn_mono, btn_outline, btn_run, dot, lav_pill};
use crate::widgets::{
    lucide_icon, parse_srt_cues, selectable_markdown, unwrap_steward_message,
};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::StyledExt;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, StyledImage as _, Window, div, img, px,
};
use serde_json::Value;

impl RuntimeDeskApp {
    /// 1:1 渲染 `运行台.zip/src/views/Room.tsx`。
    pub fn render_room(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let Some(detail) = self.current_detail.clone() else {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .text_color(c(p.ink_muted))
                .child("正在载入房间数据…");
        };

        let inst = &detail["instance"];
        let iid = inst["id"].as_str().unwrap_or("").to_owned();
        let name = inst["name"].as_str().unwrap_or("未命名房间").to_owned();
        let card_id = inst["card_id"].as_str().unwrap_or("").to_owned();
        let status = inst["status"].as_str().unwrap_or("paused").to_owned();
        let paused = status == "paused";
        let is_running = self.live_running_instance.as_deref() == Some(iid.as_str());
        let trigger_txt = format_trigger_short(&inst["trigger"]);
        let next_txt = inst["trigger"]["next_due_epoch"]
            .as_u64()
            .map(|e| format!("下次 {}", format_epoch_short(e)))
            .unwrap_or_else(|| {
                if paused {
                    "不会自动运行".into()
                } else {
                    "待触发".into()
                }
            });

        // 真实后端路径：rounds 在 detail["memory"]["rounds"]，presets & steps 在 self.catalog_cards
        let rounds = detail["memory"]["rounds"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let card_val = self
            .catalog_cards
            .iter()
            .find(|c| c["id"].as_str() == Some(card_id.as_str()))
            .cloned()
            .unwrap_or(Value::Null);
        let card_presets = card_val["presets"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let card_steps = card_val["steps"]
            .as_array()
            .cloned()
            .unwrap_or_default();

        let total_rounds = inst["total_rounds"]
            .as_u64()
            .unwrap_or(rounds.len() as u64);
        let today_cost = detail["usage_summary"]["today_cost_usd"]
            .as_f64()
            .unwrap_or(0.0);
        let rev = detail["release"]["current_rev"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("r01")
            .to_owned();
        let rounds_cnt = rounds.len();
        let ok_cnt = rounds
            .iter()
            .filter(|r| r["status"].as_str() == Some("succeeded"))
            .count();
        let ok_pct = if rounds_cnt > 0 {
            ((ok_cnt * 100) / rounds_cnt).min(100)
        } else {
            100
        };
        let avg_ms = {
            let mut sum = 0u64;
            let mut cnt = 0u64;
            for r in &rounds {
                if let Some(d) = r["duration_ms"].as_u64().filter(|&d| d > 0) {
                    sum += d;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                format_duration_ms(sum / cnt)
            } else {
                "—".into()
            }
        };

        let status_dot_col = if is_running {
            p.lav
        } else if paused {
            p.ink_muted
        } else if status == "needs_attention" {
            p.warn
        } else {
            p.ok
        };
        let status_lbl = if is_running {
            "执行中"
        } else if paused {
            "已暂停"
        } else if status == "needs_attention" {
            "需关注"
        } else {
            "值班中"
        };
        let status_txt_col = if is_running {
            p.lav
        } else if paused {
            p.ink_secondary
        } else if status == "needs_attention" {
            p.warn
        } else {
            p.accent
        };

        let iid_pause = iid.clone();
        let iid_wake = iid.clone();
        let has_presets = !card_presets.is_empty();

        // ===== 1. 房间顶栏（24px 标题 + 单行元数据 + 右侧按钮组） =====
        let header_top = div()
            .px(px(32.))
            .h_flex()
            .items_start()
            .justify_between()
            .gap(px(24.))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .v_flex()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(24.))
                            .line_height(px(30.))
                            .font_bold()
                            .text_color(c(p.ink))
                            .child(name),
                    )
                    .child(
                        div()
                            .mt(px(8.))
                            .h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.))
                            .text_color(c(p.ink_muted))
                            .child(dot(status_dot_col))
                            .child(div().text_color(c(status_txt_col)).child(status_lbl))
                            .child("·")
                            .child(trigger_txt)
                            .child("·")
                            .child(next_txt)
                            .child("·")
                            .child(format!("共 {total_rounds} 轮"))
                            .child("·")
                            .child(format!("今日 ${today_cost:.2}"))
                            .child("·")
                            .child(format!("版本 {rev}")),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .when(has_presets, |d| {
                        d.child(
                            div()
                                .id("room-preset-trigger")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.room_preset_popover_open = !this.room_preset_popover_open;
                                    cx.notify();
                                }))
                                .child(
                                    btn_outline(None, "预设", p)
                                        .child(lucide_icon("chevron-down", 13.0, p.ink_muted)),
                                ),
                        )
                    })
                    .child(
                        div()
                            .id("room-toggle-pause")
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.trigger_toggle_pause(iid_pause.clone(), paused, cx);
                            }))
                            .child(btn_outline(
                                Some(if paused { "play" } else { "hand" }),
                                if paused { "恢复" } else { "暂停" },
                                p,
                            )),
                    )
                    .child(
                        div()
                            .id("room-wake-now")
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !is_running {
                                    this.trigger_wake_now(iid_wake.clone(), cx);
                                }
                            }))
                            .child(btn_run(
                                Some(if is_running { "loader-circle" } else { "play" }),
                                if is_running { "运行中" } else { "立即运行" },
                                p,
                            )),
                    )
                    .child(div().mx(px(4.)).w(px(1.)).h(px(20.)).bg(c(p.border)))
                    .child(
                        div()
                            .id("room-reflect-btn")
                            .cursor_pointer()
                            .h(px(32.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.5))
                            .font_medium()
                            .text_color(c(p.ink_secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefs.runtime_steward_open = true;
                                this.save_prefs();
                                this.trigger_reflection(cx);
                            }))
                            .child(lucide_icon("sparkles", 14.0, p.ink_secondary))
                            .child("复盘"),
                    )
                    .child(
                        div()
                            .id("room-refresh-btn")
                            .cursor_pointer()
                            .w(px(32.))
                            .h(px(32.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.refresh_current_room(window, cx);
                            }))
                            .child(lucide_icon("refresh-cw", 14.5, p.ink_secondary)),
                    ),
            );

        // ===== 2. 1.5px 下划线 Tab 条 + 右侧统计 =====
        let tabs_bar = div()
            .mt(px(20.))
            .px(px(32.))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .gap(px(24.))
            .children(
                [
                    (RoomTab::Outputs, "产出", Some(rounds_cnt)),
                    (RoomTab::Materials, "素材仓", None),
                    (RoomTab::Settings, "策略与排程", None),
                    (RoomTab::Logs, "运行记录", None),
                ]
                .into_iter()
                .map(|(tab, lbl, cnt)| {
                    let act = self.room_tab == tab;
                    div()
                        .id(SharedString::from(format!("rtab-{lbl}")))
                        .relative()
                        .cursor_pointer()
                        .h(px(40.))
                        .h_flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(13.))
                        .font_medium()
                        .text_color(c(if act { p.ink } else { p.ink_muted }))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.room_tab = tab;
                            this.room_preset_popover_open = false;
                            if tab == RoomTab::Materials {
                                this.load_room_materials(cx);
                            } else if tab == RoomTab::Settings {
                                this.sync_room_settings_inputs(window, cx);
                            }
                            cx.notify();
                        }))
                        .child(lbl)
                        .when_some(cnt, |d, n| {
                            d.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(p.ink_muted))
                                    .child(n.to_string()),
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
            )
            .child(
                div()
                    .ml_auto()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(11.5))
                    .text_color(c(p.ink_muted))
                    .child(format!("成功率 {ok_pct}%"))
                    .child("·")
                    .child(format!("平均耗时 {avg_ms}")),
            );

        // ===== 3. 实时分段进度条（仅在执行中显示，空闲 0px） =====
        let live_bar = if is_running {
            Some(self.render_live_run_bar(&card_steps))
        } else {
            None
        };

        // ===== 4. 补跑缺席提示条 =====
        let missed_cnt = inst["missed_pending_count"].as_u64().unwrap_or(0);
        let missed_bar = if missed_cnt > 0 {
            Some(
                div()
                    .flex_shrink_0()
                    .px(px(32.))
                    .py(px(10.))
                    .bg(c(p.warn_soft))
                    .border_b_1()
                    .border_color(c(p.warn_border))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.5))
                            .text_color(c(p.ink))
                            .child(lucide_icon("triangle-alert", 14.0, p.warn))
                            .child(format!("检测到 {missed_cnt} 轮关机期间错过的定时任务")),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id("missed-run-now")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_resolve_missed("run_once", cx);
                                    }))
                                    .child(btn_mono(None, "立即补跑 1 轮", p).h(px(26.)).text_size(px(12.))),
                            )
                            .child(
                                div()
                                    .id("missed-skip")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_resolve_missed("skip", cx);
                                    }))
                                    .child(btn_outline(None, "跳过", p).h(px(26.)).text_size(px(12.))),
                            ),
                    ),
            )
        } else {
            None
        };

        // ===== 5. 分页主体 =====
        let tab_body = match self.room_tab {
            RoomTab::Outputs => self.render_outputs_tab(&detail, &rounds, &card_steps, cx),
            RoomTab::Materials => self.render_materials_tab(cx),
            RoomTab::Settings => self.render_settings_tab(&detail, window, cx),
            RoomTab::Logs => self.render_logs_tab(&detail, cx),
        };

        // ===== 6. 预设切换弹出菜单（绑定真实 card_presets） =====
        let preset_popover = if self.room_preset_popover_open && !card_presets.is_empty() {
            Some(self.render_room_preset_popover(&card_presets, cx))
        } else {
            None
        };

        div()
            .relative()
            .size_full()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .v_flex()
            .child(
                div()
                    .flex_shrink_0()
                    .pt(px(24.))
                    .v_flex()
                    .child(header_top)
                    .child(tabs_bar),
            )
            .when_some(live_bar, |d, b| d.child(b))
            .when_some(missed_bar, |d, b| d.child(b))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .v_flex()
                    .child(tab_body),
            )
            .when_some(preset_popover, |d, pop| d.child(pop))
    }

    fn render_live_run_bar(&self, card_steps: &[Value]) -> Div {
        let p = self.p();
        let total_steps = self.live_step_order.len().max(card_steps.len()).max(1);
        let done_steps = self
            .live_step_states
            .values()
            .filter(|st| st.as_str() == "succeeded" || st.as_str() == "done")
            .count();
        let cur_idx = done_steps.min(total_steps.saturating_sub(1));
        let cur_name = self
            .live_step_order
            .get(cur_idx)
            .cloned()
            .or_else(|| {
                card_steps
                    .get(cur_idx)
                    .and_then(|s| s["title"].as_str().or_else(|| s["id"].as_str()))
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| format!("步骤 {}", cur_idx + 1));
        let elapsed = self
            .live_started_at
            .map(|st| self.live_tick_epoch.saturating_sub(st))
            .unwrap_or(0);

        div()
            .flex_shrink_0()
            .px(px(32.))
            .py(px(10.))
            .bg(c(p.rail))
            .border_b_1()
            .border_color(c(p.border))
            .v_flex()
            .gap(px(8.))
            .child(
                div().h_flex().gap(px(4.)).children((0..total_steps).map(|i| {
                    let filled = i <= cur_idx;
                    div()
                        .flex_1()
                        .h(px(3.))
                        .rounded_full()
                        .bg(c(if filled { p.lav } else { p.track }))
                })),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.5))
                    .child(
                        div()
                            .text_color(c(p.ink_secondary))
                            .child(format!(
                                "正在执行 {:02}/{:02} · {} · {}s",
                                cur_idx + 1,
                                total_steps,
                                cur_name,
                                elapsed
                            )),
                    )
                    .child(
                        div()
                            .text_color(c(p.ink_muted))
                            .child("完成后将自动归档到产出"),
                    ),
            )
    }

    fn render_room_preset_popover(&self, presets: &[Value], cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        div()
            .id("room-preset-backdrop")
            .absolute()
            .inset_0()
            .on_click(cx.listener(|this, _, _, cx| {
                this.room_preset_popover_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("room-preset-popover")
                    .absolute()
                    .top(px(62.))
                    .right(px(284.))
                    .w(px(280.))
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border_strong))
                    .p(px(6.))
                    .v_flex()
                    .gap(px(2.))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .children(presets.iter().enumerate().map(|(pi, pr)| {
                        let pname = pr["name"]
                            .as_str()
                            .or_else(|| pr["id"].as_str())
                            .unwrap_or("预设")
                            .to_owned();
                        let desc = pr["purpose"]
                            .as_str()
                            .or_else(|| pr["description"].as_str())
                            .unwrap_or("下一轮起自动应用此套场景预设")
                            .to_owned();
                        let pr_c = pr.clone();
                        div()
                            .id(SharedString::from(format!("rpop-pre-{pi}")))
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(8.))
                            .rounded(px(6.))
                            .v_flex()
                            .gap(px(2.))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.room_preset_popover_open = false;
                                this.apply_preset_to_room(&pr_c, true, window, cx);
                            }))
                            .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child(pname))
                            .child(div().truncate().text_size(px(11.5)).text_color(c(p.ink_muted)).child(desc))
                    })),
            )
            .into_any_element()
    }

    /// 1:1 渲染 `RoomTabs.tsx` `OutputsTab`（280px ListPane + max-w-[840px] 社论级产出详情）。
    fn render_outputs_tab(
        &mut self,
        detail: &Value,
        rounds: &[Value],
        card_steps: &[Value],
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        if rounds.is_empty() {
            return div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .child(div().text_size(px(15.)).font_semibold().text_color(c(p.ink)).child("还没有产出"))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(c(p.ink_muted))
                        .child("点击右上角「立即运行」，第一轮成品会出现在这里。"),
                );
        }

        let q = self.round_search_input.read(cx).value().to_string().to_lowercase();
        // 按最新轮次优先倒序展示（对齐旧版及用户习惯）
        let mut indexed: Vec<(usize, &Value)> = rounds.iter().enumerate().collect();
        indexed.reverse();

        let filtered: Vec<(usize, Value)> = indexed
            .into_iter()
            .filter(|(_, r)| {
                let st = r["status"].as_str().unwrap_or("");
                let ok_filter = match self.round_filter {
                    RoundFilter::All => true,
                    RoundFilter::Succeeded => st == "succeeded",
                    RoundFilter::Failed => st != "succeeded",
                };
                if !ok_filter {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                let head = extract_round_headline(r).to_lowercase();
                let rid = r["round_id"].as_str().unwrap_or("").to_lowercase();
                head.contains(&q) || rid.contains(&q)
            })
            .map(|(i, r)| (i, r.clone()))
            .collect();

        let default_sel = rounds.len().saturating_sub(1);
        let sel_idx = if self.selected_round_idx < rounds.len() {
            self.selected_round_idx
        } else {
            default_sel
        };
        let cur_round = rounds[sel_idx].clone();
        let view = self.cached_round_view(&cur_round);

        // ===== 左 280px ListPane =====
        let list_w = self.prefs.runtime_rounds_width.clamp(264.0, 340.0);
        let left_pane = div()
            .w(px(list_w))
            .flex_shrink_0()
            .h_full()
            .overflow_hidden()
            .border_r_1()
            .border_color(c(p.border))
            .bg(c(p.rail))
            .v_flex()
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(16.))
                    .pt(px(14.))
                    .pb(px(12.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(10.))
                    .child(Input::new(&self.round_search_input))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div().h_flex().gap(px(14.)).children(
                                    [
                                        (RoundFilter::All, "全部"),
                                        (RoundFilter::Succeeded, "成功"),
                                        (RoundFilter::Failed, "异常"),
                                    ]
                                    .into_iter()
                                    .map(|(f, lbl)| {
                                        let act = self.round_filter == f;
                                        div()
                                            .id(SharedString::from(format!("rf-{lbl}")))
                                            .cursor_pointer()
                                            .text_size(px(12.))
                                            .font_medium()
                                            .text_color(c(if act { p.ink } else { p.ink_muted }))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.round_filter = f;
                                                cx.notify();
                                            }))
                                            .child(lbl)
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(c(p.ink_muted))
                                    .child(format!("{} 份", filtered.len())),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .size_full()
                            .p(px(10.))
                            .v_flex()
                            .gap(px(3.))
                            .when(filtered.is_empty(), |d| {
                                d.child(
                                    div()
                                        .px(px(10.))
                                        .py(px(18.))
                                        .text_size(px(12.))
                                        .text_color(c(p.ink_muted))
                                        .child("没有匹配的产出"),
                                )
                            })
                            .children(filtered.into_iter().take(120).map(|(orig_i, r)| {
                                let act = orig_i == sel_idx;
                                let st = r["status"].as_str().unwrap_or("");
                                let is_err = st != "succeeded";
                                let title = extract_round_headline(&r);
                                let when = r["timestamp_epoch"]
                                    .as_u64()
                                    .map(format_epoch_short)
                                    .unwrap_or_else(|| "—".into());
                                let dur = r["duration_ms"]
                                    .as_u64()
                                    .map(format_duration_ms)
                                    .unwrap_or_else(|| "—".into());
                                div()
                                    .id(SharedString::from(format!("round-item-{orig_i}")))
                                    .relative()
                                    .cursor_pointer()
                                    .rounded(px(6.))
                                    .px(px(12.))
                                    .py(px(10.))
                                    .bg(c(if act { p.surface } else { p.rail }))
                                    .when(act, |d| d.border_1().border_color(c(p.border)))
                                    .v_flex()
                                    .gap(px(4.))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.selected_round_idx = orig_i;
                                        cx.notify();
                                    }))
                                    .when(act, |d| {
                                        d.child(div().absolute().left(px(0.)).top(px(12.)).child(lav_pill(16.0, p.lav)))
                                    })
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(13.))
                                            .font_medium()
                                            .text_color(c(if act { p.ink } else { p.ink_secondary }))
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap(px(5.))
                                            .text_size(px(11.))
                                            .text_color(c(p.ink_muted))
                                            .when(is_err, |d| d.child(dot(p.warn)))
                                            .child(format!("{when} · {dur}")),
                                    )
                            }))
                            .overflow_y_scrollbar(),
                    ),
            );

        // ===== 右侧 max-w-[840px] 社论级产出详情 =====
        let st = cur_round["status"].as_str().unwrap_or("succeeded");
        let is_ok = st == "succeeded";
        let rid = cur_round["round_id"].as_str().unwrap_or("round").to_owned();
        let dur_s = cur_round["duration_ms"]
            .as_u64()
            .map(format_duration_ms)
            .unwrap_or_else(|| "—".into());
        let date_s = cur_round["timestamp_epoch"]
            .as_u64()
            .map(format_epoch_short)
            .unwrap_or_else(|| "—".into());
        let err_code = cur_round["error_code"].as_str().unwrap_or("").to_owned();
        let err_msg = cur_round["error_message"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        let first_path = view
            .docs
            .first()
            .map(|d| d.path.clone())
            .or_else(|| view.images.first().map(|m| m.path.clone()))
            .or_else(|| view.videos_audio.first().map(|m| m.path.clone()));

        let mut strip_items: Vec<(String, String)> = view
            .scalars
            .iter()
            .take(4)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if strip_items.len() < 4 {
            strip_items.push(("视觉取证".into(), format!("{} 张", view.images.len())));
        }
        if strip_items.len() < 4 {
            strip_items.push(("生成文档".into(), format!("{} 份", view.docs.len())));
        }
        if strip_items.len() < 4 {
            strip_items.push(("执行耗时".into(), dur_s.clone()));
        }
        if strip_items.len() < 4 {
            strip_items.push(("轮次编号".into(), rid.clone()));
        }
        strip_items.truncate(4);

        let card_id_meta = detail["instance"]["card_id"].as_str().unwrap_or("-").to_owned();
        let rid_diag = rid.clone();
        let ec_diag = err_code.clone();
        let err_diag = err_msg.clone();

        let mut article = div()
            .w_full()
            .max_w(px(840.))
            .mx_auto()
            .px(px(40.))
            .pt(px(28.))
            .pb(px(56.))
            .v_flex()
            .gap(px(20.))
            .child(
                div()
                    .v_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .h_flex()
                            .items_start()
                            .justify_between()
                            .gap(px(20.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(22.))
                                    .line_height(px(30.))
                                    .font_bold()
                                    .text_color(c(p.ink))
                                    .child(view.headline.clone()),
                            )
                            .when_some(first_path, |d, path_open| {
                                d.child(
                                    div()
                                        .id("out-open-dir")
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.reveal_round_media(path_open.clone(), cx);
                                        }))
                                        .child(btn_outline(Some("folder-open"), "打开目录", p).h(px(30.))),
                                )
                            }),
                    )
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(12.))
                            .text_color(c(p.ink_muted))
                            .child(dot(if is_ok { p.ok } else { p.warn }))
                            .child(
                                div()
                                    .text_color(c(if is_ok { p.ink_secondary } else { p.warn }))
                                    .child(if is_ok { "已完成" } else { "执行异常" }),
                            )
                            .child("·")
                            .child(format!("耗时 {dur_s}"))
                            .child("·")
                            .child(date_s)
                            .when(!view.submeta.is_empty(), |d| d.child("·").child(view.submeta.clone())),
                    ),
            );

        if !is_ok {
            article = article.child(
                div()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c(p.warn_border))
                    .bg(c(p.warn_soft))
                    .px(px(16.))
                    .py(px(12.))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_flex()
                            .items_center()
                            .gap(px(10.))
                            .child(lucide_icon("triangle-alert", 15.0, p.warn))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.5))
                                    .text_color(c(p.ink))
                                    .child(if err_msg.is_empty() {
                                        "本轮未能完整落盘，可在「日志」页查看具体报错。".to_owned()
                                    } else {
                                        err_msg
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("out-diag-steward")
                            .flex_shrink_0()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.ask_steward_diagnose_round(
                                    rid_diag.clone(),
                                    ec_diag.clone(),
                                    err_diag.clone(),
                                    window,
                                    cx,
                                );
                            }))
                            .child(btn_outline(Some("sparkles"), "交给管家诊断", p).h(px(28.)).text_size(px(12.))),
                    ),
            );
        }

        // 4 列核心指标条
        article = article.child(
            div()
                .rounded(px(12.))
                .border_1()
                .border_color(c(p.border))
                .bg(c(p.surface))
                .overflow_hidden()
                .h_flex()
                .children(strip_items.into_iter().enumerate().map(|(si, (k, v))| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(si > 0, |d| d.border_l_1().border_color(c(p.border)))
                        .px(px(18.))
                        .py(px(14.))
                        .v_flex()
                        .gap(px(4.))
                        .child(div().text_size(px(11.)).font_medium().text_color(c(p.ink_muted)).child(k))
                        .child(div().truncate().text_size(px(16.)).font_semibold().text_color(c(p.ink)).child(v))
                })),
        );

        // 双列实拍证据图
        if !view.images.is_empty() {
            let mut img_rows = div().v_flex().gap(px(14.));
            for (ri, pair) in view.images.chunks(2).enumerate() {
                let mut row_el = div().h_flex().gap(px(14.));
                for (ci, media) in pair.iter().enumerate() {
                    let ttl = media.label.clone();
                    let orig_path = media.path.clone();
                    let thumb_opt = self.thumb_or_queue(&orig_path, 480, cx);
                    let ttl_open = ttl.clone();
                    let path_open = orig_path.clone();
                    row_el = row_el.child(
                        div()
                            .id(SharedString::from(format!("out-img-{ri}-{ci}")))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .v_flex()
                            .gap(px(8.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.active_modal = RuntimeModal::ImageLightbox {
                                    title: ttl_open.clone(),
                                    path: path_open.clone(),
                                };
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .h(px(210.))
                                    .rounded(px(10.))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .bg(c(p.recess))
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(if let Some(pb) = thumb_opt {
                                        img(pb).w_full().h_full().object_fit(ObjectFit::Cover).into_any_element()
                                    } else {
                                        lucide_icon("images", 20.0, p.ink_muted).into_any_element()
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(c(p.ink_muted))
                                    .child(format!("{} · {}", ttl, media.size_label)),
                            ),
                    );
                }
                if pair.len() == 1 {
                    row_el = row_el.child(div().flex_1());
                }
                img_rows = img_rows.child(row_el);
            }
            article = article.child(img_rows);
        }

        // 视频/音频成品直达条
        if !view.videos_audio.is_empty() {
            article = article.child(
                div()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(c(p.border))
                    .bg(c(p.surface))
                    .overflow_hidden()
                    .v_flex()
                    .children(view.videos_audio.iter().enumerate().map(|(vi, m)| {
                        let mp = m.path.clone();
                        let mp_rev = m.path.clone();
                        div()
                            .h(px(48.))
                            .px(px(18.))
                            .when(vi > 0, |d| d.border_t_1().border_color(c(p.border)))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(lucide_icon("play", 13.5, p.accent))
                                    .child(div().truncate().text_size(px(13.)).font_medium().text_color(c(p.ink)).child(m.label.clone()))
                                    .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child(m.size_label.clone())),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("va-play-{vi}")))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let _ = open_file_in_os(&mp);
                                                this.set_toast("已调用系统播放器打开", cx);
                                            }))
                                            .child(btn_outline(Some("play"), "播放", p).h(px(26.)).text_size(px(11.5))),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("va-dir-{vi}")))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.reveal_round_media(mp_rev.clone(), cx);
                                            }))
                                            .child(btn_outline(Some("folder-open"), "定位", p).h(px(26.)).text_size(px(11.5))),
                                    ),
                            )
                    })),
            );
        }

        // 带边框编辑简报 / 多文档阅读卡
        for (di, doc) in view.docs.iter().enumerate() {
            let copy_body = doc.body.clone();
            let doc_path = doc.path.clone();
            let char_cnt = doc.body.chars().count();
            let body_el = if doc.kind == "json" {
                if let Ok(parsed) = serde_json::from_str::<Value>(&doc.body) {
                    crate::human_view::render_human_json_cards(
                        &format!("rt-doc-{di}"),
                        &parsed,
                        p,
                        Some("该产出摘要暂无更多细节。"),
                    )
                    .into_any_element()
                } else {
                    selectable_markdown(SharedString::from(format!("doc-md-{di}")), doc.body.clone())
                }
            } else if doc.kind == "srt" {
                let cues = parse_srt_cues(&doc.body);
                div()
                    .v_flex()
                    .gap(px(8.))
                    .children(cues.into_iter().map(|(idx_s, ts, line)| {
                        div()
                            .h_flex()
                            .items_start()
                            .gap(px(12.))
                            .text_size(px(12.5))
                            .child(div().w(px(24.)).text_color(c(p.ink_muted)).child(idx_s))
                            .child(div().w(px(150.)).flex_shrink_0().text_color(c(p.ink_muted)).child(ts))
                            .child(div().flex_1().text_color(c(p.ink_secondary)).child(line))
                    }))
                    .into_any_element()
            } else {
                selectable_markdown(SharedString::from(format!("doc-md-{di}")), doc.body.clone())
            };

            article = article.child(
                div()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(c(p.border))
                    .bg(c(p.surface))
                    .overflow_hidden()
                    .v_flex()
                    .child(
                        div()
                            .h(px(44.))
                            .px(px(20.))
                            .border_b_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_center()
                            .gap(px(10.))
                            .child(lucide_icon("book-open", 14.0, p.ink_muted))
                            .child(div().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child(doc.label.clone()))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(p.ink_muted))
                                    .child(format!("约 {char_cnt} 字 · {}", doc.size_label)),
                            )
                            .child(
                                div()
                                    .ml_auto()
                                    .h_flex()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("doc-cp-{di}")))
                                            .cursor_pointer()
                                            .px(px(8.))
                                            .py(px(4.))
                                            .rounded(px(5.))
                                            .h_flex()
                                            .items_center()
                                            .gap(px(5.))
                                            .text_size(px(12.))
                                            .text_color(c(p.ink_secondary))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.copy_to_clipboard(copy_body.clone(), "文档内容", cx);
                                            }))
                                            .child(lucide_icon("copy", 12.5, p.ink_muted))
                                            .child("复制"),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("doc-open-{di}")))
                                            .cursor_pointer()
                                            .px(px(8.))
                                            .py(px(4.))
                                            .rounded(px(5.))
                                            .h_flex()
                                            .items_center()
                                            .gap(px(5.))
                                            .text_size(px(12.))
                                            .text_color(c(p.ink_secondary))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let _ = open_file_in_os(&doc_path);
                                                this.set_toast("已调用系统默认程序打开", cx);
                                            }))
                                            .child(lucide_icon("arrow-up-right", 12.5, p.ink_muted))
                                            .child("打开"),
                                    ),
                            ),
                    )
                    .child(div().px(px(28.)).py(px(22.)).child(body_el)),
            );
        }

        // 可折叠「步骤轨迹与本轮参数」卡片（绑定真实 card_steps）
        article = article.child(
            div()
                .rounded(px(12.))
                .border_1()
                .border_color(c(p.border))
                .bg(c(p.surface))
                .overflow_hidden()
                .v_flex()
                .child(
                    div()
                        .id("out-trace-toggle")
                        .cursor_pointer()
                        .h(px(44.))
                        .px(px(20.))
                        .h_flex()
                        .items_center()
                        .gap(px(10.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.steps_trace_expanded = !this.steps_trace_expanded;
                            cx.notify();
                        }))
                        .child(div().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child("步骤轨迹与本轮参数"))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(c(p.ink_muted))
                                .child(format!("{} 步 · {rid}", card_steps.len())),
                        )
                        .child(
                            div().ml_auto().child(lucide_icon(
                                if self.steps_trace_expanded { "chevron-up" } else { "chevron-down" },
                                14.5,
                                p.ink_muted,
                            )),
                        ),
                )
                .when(self.steps_trace_expanded, |d| {
                    d.child(
                        div()
                            .border_t_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .child(
                                div()
                                    .flex_1()
                                    .px(px(20.))
                                    .py(px(16.))
                                    .v_flex()
                                    .gap(px(10.))
                                    .children(card_steps.iter().enumerate().map(|(si, st_v)| {
                                        let label = st_v["title"]
                                            .as_str()
                                            .or_else(|| st_v["label"].as_str())
                                            .or_else(|| st_v["id"].as_str())
                                            .unwrap_or("step");
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .text_size(px(12.5))
                                            .child(lucide_icon(
                                                if is_ok { "circle-check" } else { "triangle-alert" },
                                                13.5,
                                                if is_ok { p.ok } else { p.warn },
                                            ))
                                            .child(div().w(px(22.)).text_color(c(p.ink_muted)).child(format!("{:02}", si + 1)))
                                            .child(div().flex_1().text_color(c(p.ink_secondary)).child(label.to_owned()))
                                    })),
                            )
                            .child(
                                div()
                                    .w(px(240.))
                                    .border_l_1()
                                    .border_color(c(p.border))
                                    .bg(c(p.rail))
                                    .px(px(18.))
                                    .py(px(16.))
                                    .v_flex()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .h_flex()
                                            .justify_between()
                                            .text_size(px(12.))
                                            .child(div().text_color(c(p.ink_muted)).child("卡带"))
                                            .child(div().text_color(c(p.ink_secondary)).child(card_id_meta)),
                                    )
                                    .child(
                                        div()
                                            .h_flex()
                                            .justify_between()
                                            .text_size(px(12.))
                                            .child(div().text_color(c(p.ink_muted)).child("耗时"))
                                            .child(div().text_color(c(p.ink_secondary)).child(dur_s)),
                                    ),
                            ),
                    )
                }),
        );

        let right_scroll = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(div().size_full().child(article).overflow_y_scrollbar());

        div()
            .size_full()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_row()
            .items_stretch()
            .child(left_pane)
            .child(right_scroll)
    }

    /// 1:1 渲染 `运行台.zip/src/components/AIDrawer.tsx` 本房管家浮岛抽屉（绑定真实 `detail["steward_state"]` 与 `detail["latest_briefing"]`）。
    pub fn render_room_steward_drawer(&self, detail: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let room_name = detail["instance"]["name"]
            .as_str()
            .unwrap_or("当前房间")
            .to_owned();
        let steward = &detail["steward_state"];
        let msgs = steward["messages"].as_array().cloned().unwrap_or_default();
        let proposals: Vec<Value> = steward["pending_proposals"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|pr| pr["status"].as_str() == Some("pending"))
            .collect();
        let briefing_text = detail["latest_briefing"]
            .as_object()
            .or_else(|| steward["latest_briefing"].as_object())
            .filter(|b| b.get("acknowledged").and_then(Value::as_bool) != Some(true))
            .and_then(|b| {
                b.get("summary")
                    .or_else(|| b.get("headline"))
                    .or_else(|| b.get("message"))
                    .and_then(Value::as_str)
            })
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);
        let chips = ["复盘最近一轮", "调优参数", "解释异常"];

        div()
            .w(px(340.))
            .h_full()
            .bg(c(p.rail))
            .v_flex()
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
                            .child(div().text_size(px(13.)).font_semibold().text_color(c(p.ink)).child("本房管家"))
                            .child(div().truncate().text_size(px(11.)).text_color(c(p.ink_muted)).child(room_name)),
                    )
                    .child(
                        div()
                            .id("st-eng-open")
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
                            .id("st-close-x")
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
                                this.prefs.runtime_steward_open = false;
                                this.save_prefs();
                                cx.notify();
                            }))
                            .child("×"),
                    ),
            )
            .child(
                div()
                    .id("steward-chat-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(16.))
                    .py(px(16.))
                    .v_flex()
                    .gap(px(14.))
                    .track_scroll(&self.steward_scroll)
                    .vertical_scrollbar(&self.steward_scroll)
                    .when_some(briefing_text, |d, br| {
                        d.child(
                            div()
                                .rounded(px(12.))
                                .border_1()
                                .border_color(c(p.border))
                                .bg(c(p.surface))
                                .p(px(14.))
                                .v_flex()
                                .gap(px(8.))
                                .child(div().text_size(px(11.)).font_medium().text_color(c(p.ink_muted)).child("看门狗简报"))
                                .child(div().text_size(px(12.5)).text_color(c(p.ink_secondary)).child(br))
                                .child(
                                    div()
                                        .id("st-ack-brief")
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.ack_briefing(cx);
                                        }))
                                        .child(btn_outline(Some("check"), "已阅归档", p).h(px(26.)).text_size(px(11.5))),
                                ),
                        )
                    })
                    .children(proposals.into_iter().enumerate().map(|(pi, pr)| {
                        let pid = pr["proposal_id"]
                            .as_str()
                            .or_else(|| pr["id"].as_str())
                            .unwrap_or("")
                            .to_owned();
                        let pid_a = pid.clone();
                        let pid_r = pid.clone();
                        let ttl = pr["title"]
                            .as_str()
                            .or_else(|| pr["summary"].as_str())
                            .unwrap_or("待批准提案")
                            .to_owned();
                        let det = pr["summary"]
                            .as_str()
                            .or_else(|| pr["risk_note"].as_str())
                            .unwrap_or("只影响下一轮起的参数，可随时撤回")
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
                            .child(div().text_size(px(13.)).font_semibold().text_color(c(p.ink)).child(ttl))
                            .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child(det))
                            .child(
                                div()
                                    .mt(px(6.))
                                    .h_flex()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("sp-ok-{pi}")))
                                            .flex_1()
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.decide_proposal("steward", pid_a.clone(), "confirm", cx);
                                            }))
                                            .child(btn_mono(None, "批准", p).w_full().h(px(28.)).text_size(px(12.))),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("sp-no-{pi}")))
                                            .flex_1()
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.decide_proposal("steward", pid_r.clone(), "reject", cx);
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
                                .child("我是本房管家，可以帮你复盘最近产出、定位超时异常或安全微调下一轮参数。"),
                        )
                    })
                    .children(msgs.into_iter().enumerate().map(|(mi, m)| {
                        let is_user = m["role"].as_str() == Some("user");
                        let txt = unwrap_steward_message(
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
                                    .child(txt)
                            } else {
                                div()
                                    .max_w(px(285.))
                                    .rounded(px(12.))
                                    .border_1()
                                    .border_color(c(p.border))
                                    .bg(c(p.surface))
                                    .px(px(14.))
                                    .py(px(10.))
                                    .child(selectable_markdown(SharedString::from(format!("st-md-{mi}")), txt))
                            })
                    })),
            )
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
                                    .id(SharedString::from(format!("st-chip-{ci}")))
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
                                        this.send_steward_message(Some(chip.to_owned()), window, cx);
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
                            .child(div().flex_1().min_w_0().child(Input::new(&self.steward_chat_input)))
                            .child(
                                div()
                                    .id("st-send-btn")
                                    .cursor_pointer()
                                    .w(px(28.))
                                    .h(px(28.))
                                    .rounded(px(6.))
                                    .bg(c(p.cta_bg))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.send_steward_message(None, window, cx);
                                    }))
                                    .child(lucide_icon("arrow-up", 14.0, p.cta_fg)),
                            ),
                    ),
            )
    }
}
