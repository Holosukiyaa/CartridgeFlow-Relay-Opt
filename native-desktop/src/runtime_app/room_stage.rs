//! 页面 2：专属实例房间（完整对齐 WebView：内联场景预设快切、共享余粮遥测、实时步进器、失败轮一键问管家、多文档/SRT/JSON/标量全量可划选渲染、全功能本房管家）。

use crate::runtime_app::RuntimeDeskApp;
use crate::runtime_app::state::*;
use crate::theme::c;
use crate::widgets::{
    icon_label, lucide_icon, metric_cluster, micro_badge, parse_srt_cues, selectable_code_block,
    selectable_markdown, status_dot, unwrap_steward_message, v_hairline,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, StyledExt};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ObjectFit,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage as _, Window, div,
    img, px,
};
use serde_json::Value;
use std::path::PathBuf;

impl RuntimeDeskApp {
    pub fn render_room(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let detail = self.current_detail.clone().unwrap_or(Value::Null);
        let inst = &detail["instance"];
        let inst_id = inst["id"].as_str().unwrap_or("").to_owned();
        let card_id = inst["card_id"].as_str().unwrap_or("").to_owned();
        let inst_name = inst["name"].as_str().unwrap_or("加载中…").to_owned();
        let status = inst["status"].as_str().unwrap_or("paused");
        let is_paused = status == "paused";
        let is_running = self.live_running_instance.as_deref() == Some(inst_id.as_str());
        let has_pending_inputs = inst["pending_inputs"].is_object();
        let missed = inst["missed_pending_count"].as_u64().unwrap_or(0);
        let rounds_arr = detail["memory"]["rounds"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let logs_arr = detail["logs"].as_array().cloned().unwrap_or_default();
        let total_rounds = inst["total_rounds"]
            .as_u64()
            .unwrap_or(rounds_arr.len() as u64);

        let card_presets: Vec<Value> = self
            .catalog_cards
            .iter()
            .find(|c| c["id"].as_str() == Some(card_id.as_str()))
            .and_then(|c| c["presets"].as_array())
            .cloned()
            .unwrap_or_default();

        let env_ok = self
            .env_health
            .as_ref()
            .and_then(|v| v["all_core_ready"].as_bool())
            .unwrap_or(true);

        let steward_state = &detail["steward_state"];
        let pending_proposals = steward_state["pending_proposals"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|pr| pr["status"].as_str() == Some("pending"))
                    .count()
            })
            .unwrap_or(0);
        let has_briefing = detail["latest_briefing"]
            .as_object()
            .or_else(|| steward_state["latest_briefing"].as_object())
            .is_some_and(|b| b.get("acknowledged").and_then(Value::as_bool) != Some(true));
        let steward_alert = pending_proposals > 0 || has_briefing;

        // ===== 轨道 1：46px 清爽顶栏（含房间切换器 + 内联预设快切 + 带 LED 点的环境按钮 + 素材仓计数） =====
        let (st_lbl, st_dot) = match status {
            "active" => ("值班中", p.ok),
            "needs_attention" => ("需关注", p.warn),
            _ => ("已暂停", p.ink_muted),
        };
        let inst_id_toggle = inst_id.clone();
        let inst_id_wake = inst_id.clone();

        let running_elapsed = self
            .live_started_at
            .map(|t| self.live_tick_epoch.max(now_epoch_secs()).saturating_sub(t))
            .unwrap_or(0);
        let run_btn_lbl: SharedString = if is_running {
            format!("执行中 ({running_elapsed}s)…").into()
        } else {
            "▶ 立即运行".into()
        };

        let mat_tab_lbl = if self.vault_summaries.is_empty() {
            "素材仓".to_owned()
        } else {
            format!("素材仓 {}", self.vault_summaries.len())
        };

        let rail_1 = div()
            .h(px(46.))
            .px(px(14.))
            .bg(c(p.surface))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new("room-steward-toggle")
                            .small()
                            .ghost()
                            .label(if self.prefs.runtime_steward_open {
                                "收起管家"
                            } else if steward_alert {
                                "管家 ●"
                            } else {
                                "管家"
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.prefs.runtime_steward_open = !this.prefs.runtime_steward_open;
                                this.save_prefs();
                                if this.prefs.runtime_steward_open {
                                    this.refresh_current_room(window, cx);
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("room-back-home")
                            .small()
                            .ghost()
                            .label("← 首页")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.page = RuntimePage::Dashboard;
                                this.instance_switcher_open = false;
                                this.room_preset_popover_open = false;
                                this.refresh_dashboard(cx);
                            })),
                    )
                    .child(
                        div()
                            .id("room-inst-switcher")
                            .cursor_pointer()
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(7.))
                            .bg(c(p.rail))
                            .border_1()
                            .border_color(c(p.border))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.instance_switcher_open = !this.instance_switcher_open;
                                this.room_preset_popover_open = false;
                                cx.notify();
                            }))
                            .child(div().font_semibold().text_xs().child(inst_name))
                            .child(lucide_icon("chevron-down", 12.0, p.ink_muted)),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(5.))
                            .px(px(6.))
                            .py(px(3.))
                            .child(status_dot(st_dot))
                            .child(div().text_xs().text_color(c(st_dot)).child(st_lbl)),
                    )
                    .when(!card_presets.is_empty(), |d| {
                        d.child(
                            div()
                                .id("room-preset-trigger")
                                .cursor_pointer()
                                .h_flex()
                                .items_center()
                                .gap(px(5.))
                                .px(px(9.))
                                .py(px(4.))
                                .rounded(px(6.))
                                .bg(c(p.accent_soft))
                                .border_1()
                                .border_color(c(p.accent_border))
                                .text_xs()
                                .font_semibold()
                                .text_color(c(p.accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.room_preset_popover_open = !this.room_preset_popover_open;
                                    this.instance_switcher_open = false;
                                    cx.notify();
                                }))
                                .child(icon_label("sliders-horizontal", 11.5, p.accent, "切换预设", 4.0))
                                .child(lucide_icon("chevron-down", 11.5, p.accent)),
                        )
                    }),
            )
            .child(
                div().h_flex().items_center().gap(px(6.)).children([
                    (RoomTab::Outputs, "images", format!("产出 {total_rounds}")),
                    (RoomTab::Materials, "folder-open", mat_tab_lbl),
                    (
                        RoomTab::Settings,
                        "settings",
                        if has_pending_inputs { "设置 ●".into() } else { "设置".into() },
                    ),
                    (RoomTab::Logs, "terminal", format!("日志 {}", logs_arr.len())),
                ]
                .into_iter()
                .map(|(tab, icon_name, lbl)| {
                    let active = self.room_tab == tab;
                    let col = if active { p.ink } else { p.ink_muted };
                    div()
                        .id(SharedString::from(format!("rtab-{tab:?}")))
                        .cursor_pointer()
                        .px(px(10.))
                        .py(px(10.))
                        .border_b_2()
                        .border_color(c(if active { p.accent } else { p.surface }))
                        .text_xs()
                        .font_semibold()
                        .text_color(c(col))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.room_tab = tab;
                            if tab == RoomTab::Materials {
                                this.load_room_materials(cx);
                            } else if tab == RoomTab::Settings {
                                this.sync_room_settings_inputs(window, cx);
                            }
                            cx.notify();
                        }))
                        .child(icon_label(icon_name, 12.5, if active { p.accent } else { p.ink_muted }, lbl, 4.5))
                })),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("room-env-pill")
                            .cursor_pointer()
                            .h_flex()
                            .items_center()
                            .gap(px(5.))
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
                                    .child(if env_ok { "环境就绪" } else { "待配密钥" }),
                            ),
                    )
                    .child(
                        Button::new("room-toggle-btn")
                            .small()
                            .ghost()
                            .label(if is_paused { "恢复" } else { "暂停" })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.trigger_toggle_pause(inst_id_toggle.clone(), is_paused, cx);
                            })),
                    )
                    .child(
                        Button::new("room-theme-btn")
                            .small()
                            .ghost()
                            .label("外观")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = RuntimeModal::ThemeSettings;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("room-wake-btn")
                            .small()
                            .primary()
                            .label(run_btn_lbl)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.trigger_wake_now(inst_id_wake.clone(), cx);
                            })),
                    ),
            );

        // ===== 轨道 2：36px 精密机械遥测仪表轨（含共享余粮、联动下游与最新复盘摘要） =====
        let trig_str = format_trigger_short(&inst["trigger"]);
        let next_due = inst["trigger"]["next_due_epoch"]
            .as_u64()
            .map(format_epoch_short)
            .unwrap_or_else(|| "—".into());
        let ttl_str = inst["watchdog"]["auto_pause_at_epoch"]
            .as_u64()
            .map(format_countdown)
            .unwrap_or_else(|| "常驻".into());
        let rem_rounds = inst["watchdog"]["max_rounds_remaining"]
            .as_u64()
            .map(|n| format!("剩 {n} 轮"))
            .unwrap_or_else(|| "不限轮".into());

        let succ_cnt = rounds_arr
            .iter()
            .filter(|r| r["status"].as_str() == Some("succeeded"))
            .count();
        let succ_pct = if rounds_arr.is_empty() {
            100
        } else {
            (succ_cnt * 100) / rounds_arr.len()
        };
        let durs: Vec<u64> = rounds_arr
            .iter()
            .filter_map(|r| r["duration_ms"].as_u64())
            .filter(|&d| d > 0)
            .collect();
        let avg_dur = if durs.is_empty() {
            "—".into()
        } else {
            format_duration_ms(durs.iter().sum::<u64>() / durs.len() as u64)
        };
        let wd_on = inst["watchdog"]["enabled"].as_bool().unwrap_or(true);
        let wd_refl = inst["watchdog"]["reflect_every_n_rounds"].as_u64().unwrap_or(10);
        let wd_txt = if wd_on {
            format!("每{wd_refl}轮复盘")
        } else {
            "关闭".into()
        };
        let supply_str = supply_chain_for_card(&self.supply_chain, &card_id)
            .map(|(fresh, _unb, _pin, eps)| format!("24h新料 {fresh} 条 · 够出 {eps} 期"));
        let wake_str = inst["watchdog"]["on_complete_wake_instance_id"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(|wid| self.instance_name_by_id(wid).unwrap_or_else(|| wid.to_owned()));
        let refl_summary = inst["last_reflection_summary"]
            .as_str()
            .or_else(|| detail["memory"]["last_reflection_summary"].as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.chars().take(68).collect::<String>());

        let mut rail_2_left = div()
            .h_flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .child(metric_cluster("节拍", format!("{trig_str} · 下次 {next_due}"), p))
            .child(v_hairline(p))
            .child(metric_cluster("配额", format!("{ttl_str} · {rem_rounds}"), p))
            .child(v_hairline(p))
            .child(metric_cluster("战绩", format!("{total_rounds}轮 · {succ_pct}% · 均{avg_dur}"), p));

        if let Some(sc_txt) = supply_str {
            rail_2_left = rail_2_left
                .child(v_hairline(p))
                .child(metric_cluster("共享余粮", sc_txt, p));
        }
        if let Some(wk_txt) = wake_str {
            rail_2_left = rail_2_left
                .child(v_hairline(p))
                .child(metric_cluster("联动下游", wk_txt, p));
        }
        rail_2_left = rail_2_left
            .child(v_hairline(p))
            .child(metric_cluster("看门狗", wd_txt, p));

        let rail_2 = div()
            .min_h(px(36.))
            .px(px(16.))
            .py(px(5.))
            .bg(c(p.rail))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(rail_2_left)
            .child(
                div()
                    .flex_shrink_0()
                    .h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        Button::new("room-reflect-btn")
                            .xsmall()
                            .ghost()
                            .label("复盘")
                            .on_click(cx.listener(|this, _, _, cx| this.trigger_reflection(cx))),
                    )
                    .child(
                        Button::new("room-refresh-btn")
                            .xsmall()
                            .ghost()
                            .label("刷新")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.refresh_current_room(window, cx);
                            })),
                    ),
            );

        // ===== 轨道 3：精密水平步进器 =====
        let rail_3 = self.render_mechanical_stepper(&rounds_arr, is_running, p);

        let mut header_stack = div().v_flex().child(rail_1).child(rail_2).child(rail_3);
        if let Some(rs) = refl_summary {
            header_stack = header_stack.child(
                div()
                    .px(px(16.))
                    .py(px(4.))
                    .bg(c(p.surface_soft))
                    .border_b_1()
                    .border_color(c(p.border))
                    .text_xs()
                    .text_color(c(p.ink_muted))
                    .child(format!("最近复盘洞察：{rs}")),
            );
        }
        if missed > 0 || status == "needs_attention" {
            let notice = inst["notice"]
                .as_str()
                .unwrap_or("检测到离线漏跑或需关注状态，请确认后续动作。")
                .to_owned();
            header_stack = header_stack.child(
                div()
                    .px(px(16.))
                    .py(px(7.))
                    .bg(c(p.warn_soft))
                    .border_b_1()
                    .border_color(c(p.warn_border))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(c(p.warn)).child(notice))
                    .child(
                        div()
                            .h_flex()
                            .gap(px(6.))
                            .child(
                                Button::new("missed-catchup")
                                    .xsmall()
                                    .primary()
                                    .label("补跑一轮")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_resolve_missed("catch_up_once", cx);
                                    })),
                            )
                            .child(
                                Button::new("missed-skip")
                                    .xsmall()
                                    .ghost()
                                    .label("跳过")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_resolve_missed("skip_to_next", cx);
                                    })),
                            ),
                    ),
            );
        }

        // ===== 主体分栏（左侧默认收起管家 + 右侧当前 Tab 舞台） =====
        let tab_body = match self.room_tab {
            RoomTab::Outputs => self.render_outputs_split_stage(&rounds_arr, cx),
            RoomTab::Materials => self.render_materials_tab(cx),
            RoomTab::Settings => self.render_settings_tab(&detail, window, cx),
            RoomTab::Logs => self.render_logs_tab(&detail, cx),
        };

        let mut workspace_row = div().flex_1().min_h_0().h_flex();
        if self.prefs.runtime_steward_open {
            workspace_row = workspace_row.child(self.render_room_steward_drawer(&detail, cx));
        }
        workspace_row = workspace_row.child(div().flex_1().min_w_0().h_full().child(tab_body));

        let mut root = div()
            .size_full()
            .relative()
            .v_flex()
            .child(header_stack)
            .child(workspace_row);

        // 下拉实例切换浮层 / 预设快切浮层（带点击外部关闭护盾）
        if self.instance_switcher_open || self.room_preset_popover_open {
            root = root.child(
                div()
                    .id("room-popover-dismiss")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.instance_switcher_open = false;
                        this.room_preset_popover_open = false;
                        cx.notify();
                    })),
            );
        }
        if self.instance_switcher_open {
            root = root.child(self.render_instance_switcher_popover(cx));
        }
        if self.room_preset_popover_open && !card_presets.is_empty() {
            root = root.child(self.render_room_preset_popover(&card_presets, cx));
        }
        root
    }

    fn render_mechanical_stepper(
        &self,
        rounds: &[Value],
        is_running: bool,
        p: crate::theme::CfPalette,
    ) -> Div {
        let sample_round = rounds
            .iter()
            .rev()
            .nth(self.selected_round_idx)
            .or_else(|| rounds.last());
        let mut steps: Vec<(String, String)> = sample_round
            .and_then(|r| r["steps"].as_array())
            .map(|arr| {
                arr.iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let id = s["step_id"]
                            .as_str()
                            .or_else(|| s["id"].as_str())
                            .unwrap_or("step")
                            .to_owned();
                        let st = if is_running {
                            self.live_step_states
                                .get(&id)
                                .cloned()
                                .unwrap_or_else(|| "pending".into())
                        } else {
                            s["status"].as_str().unwrap_or("succeeded").to_owned()
                        };
                        (format!("{:02} {}", i + 1, id), st)
                    })
                    .collect()
            })
            .unwrap_or_default();

        // 首轮运行（尚无历史 rounds）按真实执行顺序 live_step_order 渲染，避免 HashMap 乱序
        if steps.is_empty() && !self.live_step_order.is_empty() {
            for (i, sid) in self.live_step_order.iter().enumerate() {
                let st = self
                    .live_step_states
                    .get(sid)
                    .cloned()
                    .unwrap_or_else(|| "running".into());
                steps.push((format!("{:02} {}", i + 1, sid), st));
            }
        }

        let mut bar = div()
            .px(px(16.))
            .py(px(6.))
            .bg(c(p.surface))
            .border_b_1()
            .border_color(c(p.border))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(5.));

        if steps.is_empty() {
            return bar.child(
                div()
                    .text_xs()
                    .text_color(c(p.ink_muted))
                    .child("管线就绪 · 触发运行后在此实时显示逐步骤步进轨迹"),
            );
        }

        for (lbl, st) in steps {
            let active = st == "running" || st == "in_progress";
            let ok = st == "succeeded" || st == "ok" || st == "done";
            let err = st == "failed" || st == "error" || st == "unknown";
            let (st_zh, fg, bg, bd) = if active {
                ("执行中", p.accent, p.accent_soft, p.accent_border)
            } else if ok {
                ("已完成", p.ok, p.ok_soft, p.ok_border)
            } else if err {
                ("异常", p.err, p.err_soft, p.err_border)
            } else {
                ("待执行", p.ink_muted, p.recess, p.border)
            };

            bar = bar.child(
                div()
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(5.))
                    .bg(c(bg))
                    .border_1()
                    .border_color(c(bd))
                    .text_xs()
                    .font_semibold()
                    .text_color(c(fg))
                    .child(format!("{lbl} · {st_zh}")),
            );
        }
        bar
    }

    fn render_outputs_split_stage(&mut self, rounds_all: &[Value], cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let search_q = self.round_search_input.read(cx).value().trim().to_lowercase();

        let filtered: Vec<(usize, Value)> = rounds_all
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, r)| {
                let st = r["status"].as_str().unwrap_or("");
                let pass_f = match self.round_filter {
                    RoundFilter::All => true,
                    RoundFilter::Succeeded => st == "succeeded",
                    RoundFilter::Failed => st != "succeeded",
                };
                if !pass_f {
                    return false;
                }
                if search_q.is_empty() {
                    return true;
                }
                let head = extract_round_headline(r).to_lowercase();
                let rid = r["round_id"].as_str().unwrap_or("").to_lowercase();
                let err_c = r["error_code"].as_str().unwrap_or("").to_lowercase();
                let note = r["note"].as_str().unwrap_or("").to_lowercase();
                let outs_hit = r["outputs_summary"]
                    .as_array()
                    .is_some_and(|arr| {
                        arr.iter().any(|x| {
                            x["value"]
                                .as_str()
                                .is_some_and(|v| v.to_lowercase().contains(&search_q))
                        })
                    });
                head.contains(&search_q)
                    || rid.contains(&search_q)
                    || err_c.contains(&search_q)
                    || note.contains(&search_q)
                    || outs_hit
            })
            .map(|(orig_i, r)| (orig_i, r.clone()))
            .collect();

        if self.selected_round_idx >= filtered.len() && !filtered.is_empty() {
            self.selected_round_idx = 0;
        }
        let selected_round = filtered.get(self.selected_round_idx).map(|(_, r)| r.clone());

        let list_w = self.prefs.runtime_rounds_width.clamp(240.0, 440.0);
        let left_rail = div()
            .w(px(list_w))
            .h_full()
            .bg(c(p.rail))
            .border_r_1()
            .border_color(c(p.border))
            .v_flex()
            .child(
                div()
                    .p(px(10.))
                    .v_flex()
                    .gap(px(8.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div().h_flex().gap(px(3.)).p(px(2.)).rounded(px(7.)).bg(c(p.recess)).children(
                                    [
                                        (RoundFilter::All, "全部"),
                                        (RoundFilter::Succeeded, "成功"),
                                        (RoundFilter::Failed, "异常"),
                                    ]
                                    .into_iter()
                                    .map(|(rf, lbl)| {
                                        let act = self.round_filter == rf;
                                        div()
                                            .id(SharedString::from(format!("rf-{lbl}")))
                                            .cursor_pointer()
                                            .px(px(8.))
                                            .py(px(3.))
                                            .rounded(px(5.))
                                            .bg(c(if act { p.surface } else { p.recess }))
                                            .text_xs()
                                            .text_color(c(if act { p.ink } else { p.ink_muted }))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.round_filter = rf;
                                                this.selected_round_idx = 0;
                                                cx.notify();
                                            }))
                                            .child(lbl)
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(2.))
                                    .child(
                                        Button::new("rail-narrow")
                                            .xsmall()
                                            .ghost()
                                            .label("‹")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.prefs.runtime_rounds_width =
                                                    (this.prefs.runtime_rounds_width - 28.0).max(240.0);
                                                this.save_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("rail-wide")
                                            .xsmall()
                                            .ghost()
                                            .label("›")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.prefs.runtime_rounds_width =
                                                    (this.prefs.runtime_rounds_width + 28.0).min(440.0);
                                                this.save_prefs();
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .child(Input::new(&self.round_search_input).small()),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p(px(8.))
                    .v_flex()
                    .gap(px(6.))
                    .children(filtered.iter().enumerate().map(|(vis_idx, (orig_i, r))| {
                        let sel = vis_idx == self.selected_round_idx;
                        let st = r["status"].as_str().unwrap_or("");
                        let dot_hex = if st == "succeeded" { p.ok } else if st == "unknown" { p.warn } else { p.err };
                        let dur = r["duration_ms"].as_u64().map(format_duration_ms).unwrap_or_default();
                        let ts = r["timestamp_epoch"].as_u64().map(format_epoch_short).unwrap_or_default();
                        let headline = extract_round_headline(r);
                        let score_tag = extract_round_score_tag(r);
                        let round_num = orig_i + 1;
                        let outs_clone = r["outputs_summary"].clone();

                        div()
                            .id(SharedString::from(format!("round-item-{vis_idx}")))
                            .cursor_pointer()
                            .p(px(11.))
                            .rounded(px(8.))
                            .bg(c(if sel { p.accent_soft } else { p.surface }))
                            .border_1()
                            .border_color(c(if sel { p.accent_border } else { p.border }))
                            .when(sel, |d| d.border_l_4().border_color(c(p.accent)))
                            .v_flex()
                            .gap(px(5.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_round_idx = vis_idx;
                                this.resolve_round_media_tokens(outs_clone.clone(), cx);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(div().text_xs().font_semibold().text_color(c(p.ink_secondary)).child(format!("#{round_num}")))
                                            .child(status_dot(dot_hex)),
                                    )
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child(dur)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .line_height(px(18.))
                                    .text_color(c(p.ink))
                                    .child(headline),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_muted))
                                    .child(if score_tag.is_empty() {
                                        ts
                                    } else {
                                        format!("{ts} · {score_tag}")
                                    }),
                            )
                    }))
                    .overflow_y_scrollbar(),
            );

        let right_stage = if let Some(round) = selected_round {
            self.render_selected_round_detail(&round, cx)
        } else {
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(c(p.ink_muted))
                .child("暂无匹配轮次产出，点击右上角『▶ 立即运行』即可开启首轮实拍与沉淀。")
                .into_any_element()
        };

        div().size_full().h_flex().child(left_rail).child(right_stage)
    }

    fn render_selected_round_detail(&self, round: &Value, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let parsed = self.cached_round_view(round);
        let round_id = round["round_id"].as_str().unwrap_or("round").to_owned();
        let dur = round["duration_ms"].as_u64().map(format_duration_ms).unwrap_or_default();
        let ts = round["timestamp_epoch"].as_u64().map(format_epoch_short).unwrap_or_default();
        let usage_badge = round.get("usage").and_then(Value::as_object).and_then(|u| {
            let tok = u.get("total_tokens").and_then(Value::as_u64).unwrap_or(0);
            let cost = u.get("est_cost_usd").and_then(Value::as_f64).unwrap_or(0.0);
            if tok == 0 && cost <= 0.0 {
                None
            } else {
                Some(format!(
                    "⚡ {} tok · ${:.4}",
                    crate::runtime_app::ops_panel::format_tokens_compact(tok),
                    cost
                ))
            }
        });
        let rel_badge = round["release_rev"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let st = round["status"].as_str().unwrap_or("");
        let is_failed_or_unknown = st != "succeeded";
        let (st_lbl, st_fg, st_bg, st_bd) = if st == "succeeded" {
            ("已完成", p.ok, p.ok_soft, p.ok_border)
        } else if st == "unknown" {
            ("状态未知", p.warn, p.warn_soft, p.warn_border)
        } else {
            ("执行异常", p.err, p.err_soft, p.err_border)
        };

        let reveal_target = parsed
            .docs
            .first()
            .map(|d| d.path.clone())
            .or_else(|| parsed.images.first().map(|i| i.path.clone()))
            .or_else(|| parsed.videos_audio.first().map(|v| v.path.clone()));

        let mut stage = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(20.))
            .v_flex()
            .gap(px(16.))
            // 1. 产出主标题区
            .child(
                div()
                    .h_flex()
                    .items_start()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .v_flex()
                            .gap(px(6.))
                            .child(
                                div()
                                    .h_flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(div().text_lg().font_semibold().text_color(c(p.ink)).child(parsed.headline.clone()))
                                    .child(micro_badge(st_lbl, st_fg, st_bg, st_bd))
                                    .child(micro_badge(dur, p.ink_secondary, p.recess, p.border))
                                    .when_some(usage_badge, |d, ub| {
                                        d.child(micro_badge(ub, p.accent, p.accent_soft, p.accent_border))
                                    })
                                    .when_some(rel_badge, |d, rb| {
                                        d.child(micro_badge(rb, p.ink_secondary, p.recess, p.border))
                                    })
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child(ts)),
                            )
                            .when(!parsed.submeta.is_empty(), |d| {
                                d.child(selectable_markdown(
                                    SharedString::from(format!("rd-submeta-{round_id}")),
                                    parsed.submeta.clone(),
                                ))
                            }),
                    )
                    .when_some(reveal_target, |d, path_to_open| {
                        d.child(
                            div().flex_shrink_0().child(
                                Button::new("open-round-dir")
                                    .small()
                                    .ghost()
                                    .label("打开所在目录")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.reveal_round_media(path_to_open.clone(), cx);
                                    })),
                            ),
                        )
                    }),
            );

        // 1.5 异常/未知轮次专属诊断卡片 + 一键「让管家诊断」（对齐 WebView .as-error-panel）
        if is_failed_or_unknown {
            let err_code = round["error_code"].as_str().unwrap_or(st).to_owned();
            let err_msg = round["error_message"]
                .as_str()
                .or_else(|| round["note"].as_str())
                .unwrap_or("本轮在执行期间中断或失败，请检查下方步骤轨迹或交给本房管家一键诊断。")
                .to_owned();
            let rid_diag = round_id.clone();
            let ec_diag = err_code.clone();
            let em_diag = err_msg.clone();
            let step_pills = round["steps"].as_array().cloned().unwrap_or_default();

            stage = stage.child(
                div()
                    .p(px(14.))
                    .rounded(px(10.))
                    .bg(c(p.err_soft))
                    .border_1()
                    .border_color(c(p.err_border))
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
                                    .items_center()
                                    .gap(px(8.))
                                    .child(div().text_xs().font_bold().text_color(c(p.err)).child("本轮异常诊断面板"))
                                    .child(micro_badge(err_code, p.err, p.surface, p.err_border)),
                            )
                            .child(
                                Button::new("ask-steward-diag-btn")
                                    .xsmall()
                                    .primary()
                                    .label("🩺 让管家诊断")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.ask_steward_diagnose_round(
                                            rid_diag.clone(),
                                            ec_diag.clone(),
                                            em_diag.clone(),
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    )
                    .child(selectable_markdown(
                        SharedString::from(format!("rd-err-{round_id}")),
                        err_msg,
                    ))
                    .when(!step_pills.is_empty(), |d| {
                        d.child(div().flex().flex_wrap().gap(px(5.)).children(
                            step_pills.into_iter().map(|s| {
                                let sid = s["step_id"].as_str().or_else(|| s["id"].as_str()).unwrap_or("step");
                                let sst = s["status"].as_str().unwrap_or("unknown");
                                let ok = sst == "succeeded" || sst == "ok";
                                micro_badge(
                                    format!("{sid} · {sst}"),
                                    if ok { p.ok } else { p.err },
                                    if ok { p.ok_soft } else { p.surface },
                                    if ok { p.ok_border } else { p.err_border },
                                )
                            }),
                        ))
                    }),
            );
        }

        // 2. 实拍取证图 / 档案卡并排画廊（铺满宽屏清晰预览，点击开大图灯箱）
        if !parsed.images.is_empty() {
            let stage_thumbs: Vec<Option<PathBuf>> = parsed
                .images
                .iter()
                .map(|im| self.thumb_or_queue(&im.path, 960, cx))
                .collect();
            stage = stage.child(
                div().h_flex().gap(px(14.)).children(
                    parsed.images.iter().zip(stage_thumbs).enumerate().map(|(i, (im, thumb))| {
                        let lb_title = im.label.clone();
                        let lb_path = im.path.clone();
                        div()
                            .id(SharedString::from(format!("round-img-card-{i}")))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .rounded(px(10.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border))
                            .overflow_hidden()
                            .v_flex()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.active_modal = RuntimeModal::ImageLightbox {
                                    title: lb_title.clone(),
                                    path: lb_path.clone(),
                                };
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w_full()
                                    .h(px(276.))
                                    .bg(c(p.surface_soft))
                                    .overflow_hidden()
                                    .when_some(thumb, |box_d, thumb_pb| {
                                        box_d.child(img(thumb_pb).w_full().h_full().object_fit(ObjectFit::Contain))
                                    }),
                            )
                            .child(
                                div()
                                    .px(px(12.))
                                    .py(px(8.))
                                    .border_t_1()
                                    .border_color(c(p.border))
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(im.label.clone()))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child(im.size_label.clone())),
                            )
                    }),
                ),
            );
        }

        // 3. 视频/音频成品快捷卡
        if !parsed.videos_audio.is_empty() {
            stage = stage.child(
                div().h_flex().flex_wrap().gap(px(10.)).children(
                    parsed.videos_audio.iter().enumerate().map(|(i, m)| {
                        let p_open = m.path.clone();
                        let p_dir = m.path.clone();
                        div()
                            .p(px(12.))
                            .rounded(px(10.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_center()
                            .gap(px(10.))
                            .child(micro_badge(m.kind.to_uppercase(), p.accent, p.accent_soft, p.accent_border))
                            .child(div().text_xs().font_semibold().child(format!("{} ({})", m.label, m.size_label)))
                            .child(
                                Button::new(SharedString::from(format!("va-play-{i}")))
                                    .xsmall()
                                    .primary()
                                    .label("▶ 播放")
                                    .on_click(move |_, _, _| open_file_in_os(&p_open)),
                            )
                            .child(
                                Button::new(SharedString::from(format!("va-dir-{i}")))
                                    .xsmall()
                                    .ghost()
                                    .label("目录")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.reveal_round_media(p_dir.clone(), cx);
                                    })),
                            )
                    }),
                ),
            );
        }

        // 4. 全量多文档渲染（Markdown / SRT 字幕时间轴 / JSON / 文本，零 260 行截断、原生可鼠标划选复制）
        for (di, doc) in parsed.docs.iter().enumerate() {
            let doc_copy = doc.body.clone();
            let doc_open = doc.path.clone();
            let doc_body_el: AnyElement = if doc.kind == "srt" {
                let cues = parse_srt_cues(&doc.body);
                if cues.is_empty() {
                    selectable_code_block(SharedString::from(format!("rd-srt-{round_id}-{di}")), "text", &doc.body)
                } else {
                    div()
                        .v_flex()
                        .gap(px(5.))
                        .children(cues.into_iter().map(|(idx, tc, txt)| {
                            div()
                                .p(px(7.))
                                .rounded(px(6.))
                                .bg(c(p.rail))
                                .h_flex()
                                .gap(px(10.))
                                .text_xs()
                                .child(div().w(px(28.)).text_color(c(p.ink_muted)).child(format!("#{idx}")))
                                .child(div().w(px(176.)).font_medium().text_color(c(p.accent)).child(tc))
                                .child(div().flex_1().min_w_0().text_color(c(p.ink)).child(txt))
                        }))
                        .into_any_element()
                }
            } else if doc.kind == "json" {
                selectable_code_block(SharedString::from(format!("rd-json-{round_id}-{di}")), "json", &doc.body)
            } else {
                selectable_markdown(SharedString::from(format!("rd-md-{round_id}-{di}")), doc.body.clone())
            };

            stage = stage.child(
                div()
                    .p(px(18.))
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(12.))
                    .child(
                        div()
                            .pb(px(10.))
                            .border_b_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(div().font_semibold().text_sm().child(doc.label.clone()))
                                    .when(!doc.size_label.is_empty(), |x| {
                                        x.child(micro_badge(doc.size_label.clone(), p.ink_muted, p.recess, p.border))
                                    }),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(6.))
                                    .child(
                                        Button::new(SharedString::from(format!("doc-copy-{di}")))
                                            .xsmall()
                                            .ghost()
                                            .label("复制全文")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.copy_to_clipboard(doc_copy.clone(), "文稿全文", cx);
                                            })),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("doc-open-{di}")))
                                            .xsmall()
                                            .ghost()
                                            .label("打开文件")
                                            .on_click(move |_, _, _| open_file_in_os(&doc_open)),
                                    ),
                            ),
                    )
                    .child(doc_body_el),
            );
        }

        // 4.5 其余标量产出指标（绝不因存在 Markdown 而被吞掉！）
        if !parsed.scalars.is_empty() {
            stage = stage.child(
                div()
                    .p(px(16.))
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(8.))
                    .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("本轮其他结构化产出与指标"))
                    .children(parsed.scalars.into_iter().enumerate().map(|(si, (k, v))| {
                        div()
                            .h_flex()
                            .items_start()
                            .gap(px(10.))
                            .text_xs()
                            .child(div().w(px(150.)).flex_shrink_0().text_color(c(p.ink_muted)).child(k))
                            .child(div().flex_1().min_w_0().child(selectable_markdown(
                                SharedString::from(format!("rd-sc-{round_id}-{si}")),
                                v,
                            )))
                    })),
            );
        }

        // 5. 可折叠「步骤轨迹 (ok/total) 与本轮参数」（含 record_path 复制按钮）
        let steps_arr = round["steps"].as_array().cloned().unwrap_or_default();
        let step_total = steps_arr.len();
        let step_ok = steps_arr
            .iter()
            .filter(|s| matches!(s["status"].as_str(), Some("succeeded" | "ok" | "done")))
            .count();
        let rec_path = round["record_path"].as_str().unwrap_or("").to_owned();

        let mut trace_box = div()
            .rounded(px(10.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border))
            .v_flex()
            .child(
                div()
                    .id("toggle-steps-trace")
                    .cursor_pointer()
                    .px(px(14.))
                    .py(px(10.))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.steps_trace_expanded = !this.steps_trace_expanded;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .child(format!(
                                "{} 步骤轨迹 ({step_ok}/{step_total}) 与本轮参数快照",
                                if self.steps_trace_expanded { "▾" } else { "▸" }
                            )),
                    ),
            );

        if self.steps_trace_expanded {
            let inputs_pretty = serde_json::to_string_pretty(&round["inputs_used"]).unwrap_or_default();
            let rec_copy = rec_path.clone();
            trace_box = trace_box.child(
                div()
                    .px(px(14.))
                    .pb(px(14.))
                    .v_flex()
                    .gap(px(8.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .when(!rec_path.is_empty(), |d| {
                        d.child(
                            div()
                                .pt(px(8.))
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(div().text_xs().text_color(c(p.ink_muted)).child(format!("存证记录：{rec_path}")))
                                .child(
                                    Button::new("copy-rec-path")
                                        .xsmall()
                                        .ghost()
                                        .label("复制路径")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.copy_to_clipboard(rec_copy.clone(), "存证记录路径", cx);
                                        })),
                                ),
                        )
                    })
                    .children(steps_arr.into_iter().enumerate().map(|(i, s)| {
                        let sid = s["step_id"].as_str().or_else(|| s["id"].as_str()).unwrap_or("");
                        let sst = s["status"].as_str().unwrap_or("");
                        let ok = matches!(sst, "succeeded" | "ok" | "done");
                        let sdur = s["duration_ms"].as_u64().map(format_duration_ms).unwrap_or_default();
                        div()
                            .pt(px(6.))
                            .h_flex()
                            .justify_between()
                            .text_xs()
                            .child(format!("{:02} {sid}", i + 1))
                            .child(
                                div()
                                    .text_color(c(if ok { p.ok } else { p.err }))
                                    .child(format!("{sst} · {sdur}")),
                            )
                    }))
                    .child(
                        div()
                            .mt(px(6.))
                            .p(px(10.))
                            .rounded(px(6.))
                            .bg(c(p.rail))
                            .child(selectable_code_block(
                                SharedString::from(format!("rd-inputs-{round_id}")),
                                "json",
                                &inputs_pretty,
                            )),
                    ),
            );
        }

        stage.child(trace_box).overflow_y_scrollbar().into_any_element()
    }

    fn render_room_steward_drawer(&self, detail: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let steward = &detail["steward_state"];
        let msgs = steward["messages"].as_array().cloned().unwrap_or_default();
        let proposals: Vec<Value> = steward["pending_proposals"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|pr| pr["status"].as_str() == Some("pending"))
            .collect();
        let briefing = detail["latest_briefing"]
            .as_object()
            .or_else(|| steward["latest_briefing"].as_object())
            .filter(|b| b.get("acknowledged").and_then(Value::as_bool) != Some(true));
        let eng_lbl = self.steward_engine_label();
        let room_name = detail["instance"]["name"].as_str().unwrap_or("当前房间").to_owned();
        let rounds_cnt = detail["instance"]["total_rounds"].as_u64().unwrap_or(0);
        let is_confirm_all = self.confirm_policy == "confirm_all";
        let drawer_w = self.prefs.runtime_steward_width.clamp(300.0, 560.0);

        div()
            .w(px(drawer_w))
            .h_full()
            .bg(c(p.rail))
            .border_r_1()
            .border_color(c(p.border))
            .v_flex()
            .overflow_hidden()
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
                                    .v_flex()
                                    .child(div().font_semibold().text_xs().text_color(c(p.ink)).child("本房专属管家"))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child(eng_lbl)),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(3.))
                                    .child(
                                        Button::new("rm-st-narrow")
                                            .xsmall()
                                            .ghost()
                                            .label("‹")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.prefs.runtime_steward_width =
                                                    (this.prefs.runtime_steward_width - 36.0).max(300.0);
                                                this.save_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("rm-st-wide")
                                            .xsmall()
                                            .ghost()
                                            .label("›")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.prefs.runtime_steward_width =
                                                    (this.prefs.runtime_steward_width + 36.0).min(560.0);
                                                this.save_prefs();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("rm-steward-eng")
                                            .xsmall()
                                            .ghost()
                                            .label("引擎")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.open_steward_engine_modal(window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("rm-steward-hide")
                                            .xsmall()
                                            .ghost()
                                            .label("收起")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.prefs.runtime_steward_open = false;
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
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("确认策略"))
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .id("st-pol-hr")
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
                                            .id("st-pol-all")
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
            .when_some(briefing, |d, b| {
                let summary = b
                    .get("summary")
                    .and_then(Value::as_str)
                    .unwrap_or("有新的值班周期简报")
                    .to_owned();
                let rec = b
                    .get("recommended_action")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let sev = b.get("severity").and_then(Value::as_str).unwrap_or("").to_owned();
                let ecode = b.get("error_code").and_then(Value::as_str).unwrap_or("").to_owned();
                let quick_acts: Vec<(String, String)> = b
                    .get("suggested_quick_actions")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| {
                                let lbl = x["label"].as_str().or_else(|| x.as_str())?;
                                let prompt = x["prompt"].as_str().unwrap_or(lbl);
                                Some((lbl.to_owned(), prompt.to_owned()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                d.child(
                    div()
                        .m(px(10.))
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(c(p.accent_soft))
                        .border_1()
                        .border_color(c(p.accent_border))
                        .v_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .child(div().text_xs().font_semibold().text_color(c(p.accent)).child("周期值班简报"))
                                .child(
                                    div()
                                        .h_flex()
                                        .gap(px(4.))
                                        .when(!sev.is_empty(), |x| {
                                            x.child(micro_badge(sev, p.warn, p.warn_soft, p.warn_border))
                                        })
                                        .when(!ecode.is_empty(), |x| {
                                            x.child(micro_badge(ecode, p.err, p.err_soft, p.err_border))
                                        }),
                                ),
                        )
                        .child(div().text_xs().text_color(c(p.ink)).child(summary))
                        .when(!rec.is_empty(), |x| {
                            x.child(div().text_xs().text_color(c(p.ink_secondary)).child(rec))
                        })
                        .when(!quick_acts.is_empty(), |x| {
                            x.child(div().flex().flex_wrap().gap(px(4.)).children(
                                quick_acts.into_iter().enumerate().map(|(qi, (qlbl, qprompt))| {
                                    Button::new(SharedString::from(format!("br-qa-{qi}")))
                                        .xsmall()
                                        .primary()
                                        .label(qlbl)
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.send_steward_message(Some(qprompt.clone()), window, cx);
                                        }))
                                }),
                            ))
                        })
                        .child(
                            Button::new("ack-briefing")
                                .xsmall()
                                .ghost()
                                .label("确认已读")
                                .on_click(cx.listener(|this, _, _, cx| this.ack_briefing(cx))),
                        ),
                )
            })
            .when(!proposals.is_empty(), |d| {
                d.child(div().px(px(10.)).pt(px(8.)).v_flex().gap(px(6.)).children(
                    proposals.into_iter().enumerate().map(|(i, pr)| {
                        let pid = pr["proposal_id"]
                            .as_str()
                            .or_else(|| pr["id"].as_str())
                            .unwrap_or("")
                            .to_owned();
                        let pid_a = pid.clone();
                        let pid_r = pid.clone();
                        let txt = pr["title"]
                            .as_str()
                            .or_else(|| pr["summary"].as_str())
                            .unwrap_or("待确认调整提案")
                            .to_owned();
                        let detail_txt = pr["summary"].as_str().unwrap_or("").to_owned();
                        let risk = pr["risk_level"].as_str().unwrap_or("").to_owned();
                        let diff_lines: Vec<String> = pr["diff_lines"]
                            .as_array()
                            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                            .unwrap_or_default();
                        div()
                            .p(px(10.))
                            .rounded(px(8.))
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
                                    .child(div().text_xs().font_semibold().text_color(c(p.warn)).child(txt))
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
                                        Button::new(SharedString::from(format!("sp-ok-{i}")))
                                            .xsmall()
                                            .primary()
                                            .label("确认执行")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.decide_proposal("instance", pid_a.clone(), "confirm", cx);
                                            })),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("sp-no-{i}")))
                                            .xsmall()
                                            .ghost()
                                            .label("拒绝")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.decide_proposal("instance", pid_r.clone(), "reject", cx);
                                            })),
                                    ),
                            )
                    }),
                ))
            })
            .child(
                div()
                    .id("steward-chat-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(10.))
                    .v_flex()
                    .gap(px(8.))
                    .track_scroll(&self.steward_scroll)
                    .vertical_scrollbar(&self.steward_scroll)
                    .when(msgs.is_empty(), |d| {
                        d.child(
                            div()
                                .p(px(12.))
                                .rounded(px(9.))
                                .bg(c(p.surface))
                                .border_1()
                                .border_color(c(p.border))
                                .v_flex()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_bold()
                                        .text_color(c(p.ink))
                                        .child(format!("已值守「{room_name}」（累计 {rounds_cnt} 轮）")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c(p.ink_secondary))
                                        .child("点下方快捷指令或直接对话，可查失败原因、热更新下轮参数或调整定时排程；回复内容支持鼠标划选复制。"),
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
                            "本房管家"
                        };
                        div()
                            .p(px(10.))
                            .rounded(px(8.))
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
                            .child(selectable_markdown(SharedString::from(format!("st-md-{mi}")), text))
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
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(4.))
                            .children(["巡检状态", "诊断最近异常", "跑一轮", "每1小时跑一次"].into_iter().map(|chip| {
                                Button::new(SharedString::from(format!("schip-{chip}")))
                                    .xsmall()
                                    .ghost()
                                    .label(chip)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.send_steward_message(Some(chip.to_owned()), window, cx);
                                    }))
                            })),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap(px(6.))
                            .child(div().flex_1().child(Input::new(&self.steward_chat_input).small()))
                            .child(
                                Button::new("steward-send-btn")
                                    .small()
                                    .primary()
                                    .label("发送")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.send_steward_message(None, window, cx);
                                    })),
                            ),
                    ),
            )
    }

    fn render_instance_switcher_popover(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        div()
            .id("sw-inst-popover")
            .absolute()
            .top(px(50.))
            .left(px(140.))
            .w(px(380.))
            .max_h(px(460.))
            .p(px(6.))
            .rounded(px(10.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border_strong))
            .v_flex()
            .gap(px(4.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(self.instances.iter().enumerate().map(|(i, inst)| {
                let id = inst["id"].as_str().unwrap_or("").to_owned();
                let name = inst["name"].as_str().unwrap_or(&id).to_owned();
                let trig = format_trigger_short(&inst["trigger"]);
                let st = inst["status"].as_str().unwrap_or("paused");
                let sel = self.selected_instance_id.as_deref() == Some(id.as_str());
                div()
                    .id(SharedString::from(format!("sw-inst-{i}")))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(6.))
                    .bg(c(if sel { p.accent_soft } else { p.surface }))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_instance_room(id.clone(), window, cx);
                    }))
                    .child(
                        div()
                            .v_flex()
                            .gap(px(2.))
                            .child(div().text_xs().font_semibold().child(name))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child(trig)),
                    )
                    .child(status_dot(if st == "active" { p.ok } else { p.ink_muted }))
            }))
            .into_any_element()
    }

    fn render_room_preset_popover(&self, presets: &[Value], cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        div()
            .id("room-preset-popover")
            .absolute()
            .top(px(50.))
            .left(px(320.))
            .w(px(360.))
            .max_h(px(420.))
            .p(px(8.))
            .rounded(px(10.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border_strong))
            .v_flex()
            .gap(px(5.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().px(px(6.)).text_xs().font_semibold().text_color(c(p.ink_muted)).child("一键切换本房场景预设（下轮自动生效）"))
            .children(presets.iter().enumerate().map(|(pi, pr)| {
                let pname = pr["name"]
                    .as_str()
                    .or_else(|| pr["id"].as_str())
                    .unwrap_or("预设")
                    .to_owned();
                let purpose = pr["purpose"].as_str().unwrap_or("").to_owned();
                let pr_clone = pr.clone();
                div()
                    .id(SharedString::from(format!("rpre-{pi}")))
                    .cursor_pointer()
                    .p(px(8.))
                    .rounded(px(7.))
                    .bg(c(p.rail))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(2.))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.apply_preset_to_room(&pr_clone, true, window, cx);
                    }))
                    .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(pname))
                    .when(!purpose.is_empty(), |x| {
                        x.child(div().text_xs().text_color(c(p.ink_muted)).child(purpose))
                    })
            }))
            .into_any_element()
    }
}
