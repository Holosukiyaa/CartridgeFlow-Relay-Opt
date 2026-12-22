//! 1:1 从零重写 `设计台.zip/src/app/AgentDrawer.tsx` + `Modals.tsx`：
//! - 右侧 360px 极简 ACP AI 代理抽屉（单行顶栏 + 会话胶囊条 + 驱动/模型选择芯片 + 极简对话流 + 底部圆角输入卡）
//! - 统一 Obsidian `modal_shell` 弹窗体系：部署/分享、卡带与预设管理（带人类可读 Diff）、步骤解剖/源码（三栏 AnatomyCol）、三大外挂仓、整链体检、运行态镜像与设置中心。

use crate::author_app::AuthorDeskApp;
use crate::author_app::state::*;
use crate::human_view::{
    extract_human_trial_result, format_cn_count, human_key_label, human_scalar_value,
    render_human_json_cards,
};
use crate::runtime_app::state::open_file_in_os;
use crate::theme::{CfThemeVariant, MONO_FONT, c};
use crate::ui_kit::{btn_mono, btn_outline, dot, field_label, left_bar};
use crate::widgets::{
    format_numbered_code, lucide_icon, selectable_code_block, selectable_markdown,
};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::StyledExt;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ObjectFit,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage as _, Window, div,
    img, px, rgba,
};
use serde_json::{Value, json};
use std::path::PathBuf;

impl AuthorDeskApp {
    /// 1:1 渲染 `设计台.zip/src/app/AgentDrawer.tsx` 右侧 360px AI 代理抽屉。
    pub fn render_agent_drawer(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let active_drv_name = self.driver_display_name(&self.active_driver_id);
        let cur_step = self.metro_nodes.get(self.selected_step_idx);
        let context_label = cur_step
            .map(|n| format!("{:02} {}", self.selected_step_idx + 1, n.label))
            .unwrap_or_else(|| self.selected_card_id.clone());
        let is_disconnected = self.agent_status_text.contains("断开")
            || self.agent_status_text.contains("异常");
        let cur_model = self
            .agent_session_meta
            .as_ref()
            .and_then(|m| {
                m["current_model"]
                    .as_str()
                    .or_else(|| m["model"].as_str())
                    .or_else(|| m["config"]["model"].as_str())
            })
            .unwrap_or("默认模型")
            .to_owned();
        let avail_models: Vec<(String, String)> = self
            .agent_session_meta
            .as_ref()
            .and_then(|m| {
                m["models"]
                    .as_array()
                    .or_else(|| m["available_models"].as_array())
            })
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| {
                        let id = x["id"]
                            .as_str()
                            .or_else(|| x["value"].as_str())
                            .or_else(|| x.as_str())?;
                        let name = x["name"]
                            .as_str()
                            .or_else(|| x["label"].as_str())
                            .unwrap_or(id);
                        Some((id.to_owned(), name.to_owned()))
                    })
                    .collect()
            })
            .unwrap_or_default();

        // 1. 44px 极简顶栏（Bot + AI 助手 + [对话 | 终端] 分段器 + 关闭）
        let header = div()
            .h(px(44.))
            .flex_shrink_0()
            .pl(px(16.))
            .pr(px(8.))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .gap(px(8.))
            .child(lucide_icon("bot", 15.0, p.accent))
            .child(
                div()
                    .text_size(px(13.5))
                    .font_semibold()
                    .text_color(c(p.ink))
                    .child("AI 助手"),
            )
            .child(
                div()
                    .ml_auto()
                    .h_flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .h(px(24.))
                            .p(px(2.))
                            .rounded(px(6.))
                            .bg(c(p.recess))
                            .border_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_center()
                            .gap(px(2.))
                            .children(
                                [(AgentPaneTab::Agent, "对话"), (AgentPaneTab::Cli, "终端")]
                                    .into_iter()
                                    .map(|(tab, lbl)| {
                                        let act = self.agent_tab == tab;
                                        div()
                                            .id(SharedString::from(format!("ag-tab-{lbl}")))
                                            .cursor_pointer()
                                            .h(px(18.))
                                            .px(px(7.))
                                            .rounded(px(4.))
                                            .bg(c(if act { p.surface_soft } else { p.recess }))
                                            .h_flex()
                                            .items_center()
                                            .text_size(px(11.))
                                            .font_medium()
                                            .text_color(c(if act { p.ink } else { p.ink_muted }))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.agent_tab = tab;
                                                if tab == AgentPaneTab::Cli
                                                    && this.agent_terminal_spec.is_none()
                                                {
                                                    this.launch_agent_cli_terminal(false, cx);
                                                }
                                                cx.notify();
                                            }))
                                            .child(lbl)
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("ag-full-toggle")
                            .cursor_pointer()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(5.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.agent_fullscreen = !this.agent_fullscreen;
                                cx.notify();
                            }))
                            .child(lucide_icon("maximize-2", 12.5, p.ink_muted)),
                    )
                    .child(
                        div()
                            .id("ag-close")
                            .cursor_pointer()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(5.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(14.))
                            .text_color(c(p.ink_muted))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.agent_fullscreen = false;
                                this.prefs.author_agent_open = false;
                                this.save_prefs();
                                cx.notify();
                            }))
                            .child("×"),
                    ),
            );

        // 2. 40px 胶囊会话条 + 新建 + 紧凑会话/检查点管理入口
        let sessions_bar = div()
            .h(px(40.))
            .flex_shrink_0()
            .px(px(12.))
            .h_flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .h_flex()
                    .items_center()
                    .gap(px(4.))
                    .children(self.agent_sessions.iter().take(4).enumerate().map(|(i, s)| {
                        let sid = s["session_id"].as_str().unwrap_or("").to_owned();
                        let act = self.active_session_id.as_deref() == Some(sid.as_str());
                        let raw = s["last_user_message"]
                            .as_str()
                            .filter(|x| !x.trim().is_empty())
                            .or_else(|| s["title"].as_str())
                            .unwrap_or("新会话");
                        let short: String = if raw.chars().count() > 8 {
                            format!("{}…", raw.chars().take(7).collect::<String>())
                        } else {
                            raw.to_owned()
                        };
                        let sid_c = sid.clone();
                        div()
                            .id(SharedString::from(format!("ag-sess-{i}")))
                            .cursor_pointer()
                            .h(px(24.))
                            .px(px(10.))
                            .rounded_full()
                            .bg(c(if act { p.surface_soft } else { p.rail }))
                            .when(act, |d| d.border_1().border_color(c(p.border)))
                            .h_flex()
                            .items_center()
                            .text_size(px(11.5))
                            .text_color(c(if act { p.ink } else { p.ink_muted }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_agent_session(sid_c.clone(), cx);
                            }))
                            .child(short)
                    })),
            )
            .child(
                div()
                    .id("ag-new-sess")
                    .cursor_pointer()
                    .w(px(24.))
                    .h(px(24.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.start_new_agent_session(None, cx);
                    }))
                    .child(lucide_icon("plus", 13.0, p.ink_muted)),
            )
            .child(
                div()
                    .id("ag-actions-toggle")
                    .cursor_pointer()
                    .h(px(24.))
                    .px(px(6.))
                    .rounded(px(5.))
                    .when(self.agent_actions_open, |d| d.bg(c(p.surface_soft)))
                    .h_flex()
                    .items_center()
                    .text_size(px(11.5))
                    .text_color(c(p.ink_muted))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.agent_actions_open = !this.agent_actions_open;
                        cx.notify();
                    }))
                    .child("管理"),
            );

        // 3. 驱动 + 模型 单行芯片条 + 绿灯状态点
        let driver_strip = div()
            .flex_shrink_0()
            .px(px(12.))
            .pb(px(10.))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .id("ag-drv-chip")
                    .cursor_pointer()
                    .h(px(24.))
                    .px(px(8.))
                    .rounded(px(5.))
                    .bg(c(if self.agent_driver_menu_open {
                        p.surface_soft
                    } else {
                        p.rail
                    }))
                    .h_flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(11.5))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.agent_driver_menu_open = !this.agent_driver_menu_open;
                        this.agent_model_menu_open = false;
                        cx.notify();
                    }))
                    .child(div().text_color(c(p.ink_muted)).child("驱动"))
                    .child(div().text_color(c(p.ink_secondary)).child(active_drv_name.clone()))
                    .child(lucide_icon("chevron-down", 11.0, p.ink_muted)),
            )
            .child(
                div()
                    .id("ag-model-chip")
                    .cursor_pointer()
                    .h(px(24.))
                    .px(px(8.))
                    .rounded(px(5.))
                    .bg(c(if self.agent_model_menu_open {
                        p.surface_soft
                    } else {
                        p.rail
                    }))
                    .h_flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(11.5))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.agent_model_menu_open = !this.agent_model_menu_open;
                        this.agent_driver_menu_open = false;
                        cx.notify();
                    }))
                    .child(div().text_color(c(p.ink_muted)).child("模型"))
                    .child(
                        div()
                            .max_w(px(100.))
                            .truncate()
                            .text_color(c(p.ink_secondary))
                            .child(cur_model),
                    )
                    .child(lucide_icon("chevron-down", 11.0, p.ink_muted)),
            )
            .child(
                div()
                    .ml_auto()
                    .px(px(4.))
                    .h_flex()
                    .items_center()
                    .gap(px(5.))
                    .child(dot(if self.agent_streaming {
                        p.lav
                    } else if is_disconnected {
                        p.warn
                    } else {
                        p.ok
                    })),
            );

        // 4. 可展开的小面板（会话操作/检查点/驱动列表/模型列表）
        let active_sid = self.active_session_id.clone();
        let sub_popovers = div()
            .flex_shrink_0()
            .v_flex()
            .when(self.agent_actions_open, |d| {
                let sid_r = active_sid.clone();
                let sid_st = active_sid.clone();
                let sid_del = active_sid.clone();
                let cp_cnt = self.agent_checkpoints.len();
                d.child(
                    div()
                        .mx(px(12.))
                        .mt(px(8.))
                        .p(px(8.))
                        .rounded(px(8.))
                        .bg(c(p.surface))
                        .border_1()
                        .border_color(c(p.border))
                        .v_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .id("ag-save-cp")
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.save_agent_checkpoint(cx);
                                        }))
                                        .child(btn_outline(None, "存快照", p).h(px(24.)).px(px(8.)).text_size(px(11.))),
                                )
                                .when(cp_cnt > 0, |x| {
                                    x.child(
                                        div()
                                            .id("ag-toggle-cp")
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.agent_checkpoints_open = !this.agent_checkpoints_open;
                                                cx.notify();
                                            }))
                                            .child(btn_outline(None, format!("回溯 ({cp_cnt})"), p).h(px(24.)).px(px(8.)).text_size(px(11.))),
                                    )
                                })
                                .child(
                                    div()
                                        .id("ag-sess-fork")
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.fork_agent_session(cx);
                                        }))
                                        .child(btn_outline(None, "分叉", p).h(px(24.)).px(px(8.)).text_size(px(11.))),
                                )
                                .child(
                                    div()
                                        .id("ag-sess-main")
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.restore_agent_branch("main".into(), cx);
                                        }))
                                        .child(btn_outline(None, "主分支", p).h(px(24.)).px(px(8.)).text_size(px(11.))),
                                )
                                .when_some(sid_r, |x, sid| {
                                    x.child(
                                        div()
                                            .id("ag-sess-resume")
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.resume_agent_session(sid.clone(), false, cx);
                                            }))
                                            .child(btn_outline(None, "续接", p).h(px(24.)).px(px(8.)).text_size(px(11.))),
                                    )
                                })
                                .when_some(sid_st, |x, sid| {
                                    x.child(
                                        div()
                                            .id("ag-sess-stop")
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.stop_agent_session(sid.clone(), cx);
                                            }))
                                            .child(btn_outline(None, "停用", p).h(px(24.)).px(px(8.)).text_size(px(11.))),
                                    )
                                })
                                .when_some(sid_del, |x, sid| {
                                    x.child(
                                        div()
                                            .id("ag-sess-del")
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.delete_agent_session(sid.clone(), cx);
                                            }))
                                            .child(btn_outline(None, "删除", p).h(px(24.)).px(px(8.)).text_size(px(11.))),
                                    )
                                }),
                        )
                        .when(self.agent_checkpoints_open && !self.agent_checkpoints.is_empty(), |x| {
                            x.child(
                                div()
                                    .pt(px(6.))
                                    .border_t_1()
                                    .border_color(c(p.border))
                                    .v_flex()
                                    .gap(px(4.))
                                    .children(self.agent_checkpoints.iter().rev().take(6).enumerate().map(
                                        |(ci, cp)| {
                                            let cpid = cp["checkpoint_id"].as_str().unwrap_or("").to_owned();
                                            let title = cp["title"].as_str().unwrap_or(&cpid).to_owned();
                                            let cpid_c = cpid.clone();
                                            div()
                                                .h_flex()
                                                .items_center()
                                                .justify_between()
                                                .text_size(px(11.5))
                                                .child(div().truncate().text_color(c(p.ink_secondary)).child(title))
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!("cp-res-{ci}")))
                                                        .cursor_pointer()
                                                        .text_color(c(p.accent))
                                                        .on_click(cx.listener(move |this, _, window, cx| {
                                                            this.restore_agent_checkpoint(cpid_c.clone(), window, cx);
                                                        }))
                                                        .child("还原"),
                                                )
                                        },
                                    )),
                            )
                        }),
                )
            })
            .when(self.agent_driver_menu_open, |d| {
                d.child(
                    div()
                        .mx(px(12.))
                        .mt(px(8.))
                        .p(px(6.))
                        .rounded(px(8.))
                        .bg(c(p.surface))
                        .border_1()
                        .border_color(c(p.border_strong))
                        .v_flex()
                        .gap(px(2.))
                        .children(self.agent_drivers.iter().enumerate().map(|(di, drv)| {
                            let did = drv["manifest"]["id"].as_str().unwrap_or("").to_owned();
                            let dname = drv["manifest"]["name"].as_str().unwrap_or(&did).to_owned();
                            let avail = drv["available"].as_bool().unwrap_or(false);
                            let act = did == self.active_driver_id;
                            let did_c = did.clone();
                            div()
                                .id(SharedString::from(format!("ag-drv-opt-{di}")))
                                .cursor_pointer()
                                .h(px(28.))
                                .px(px(8.))
                                .rounded(px(5.))
                                .bg(c(if act { p.surface_soft } else { p.surface }))
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(12.))
                                .text_color(c(if act { p.ink } else { p.ink_secondary }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.agent_driver_menu_open = false;
                                    this.switch_agent_driver(did_c.clone(), cx);
                                }))
                                .child(dname)
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(c(if avail { p.ok } else { p.ink_muted }))
                                        .child(if avail { "可用" } else { "未就绪" }),
                                )
                        })),
                )
            })
            .when(self.agent_model_menu_open, |d| {
                d.child(
                    div()
                        .mx(px(12.))
                        .mt(px(8.))
                        .p(px(6.))
                        .rounded(px(8.))
                        .bg(c(p.surface))
                        .border_1()
                        .border_color(c(p.border_strong))
                        .v_flex()
                        .gap(px(2.))
                        .when(avail_models.is_empty(), |x| {
                            x.child(
                                div()
                                    .px(px(8.))
                                    .py(px(6.))
                                    .text_size(px(11.5))
                                    .text_color(c(p.ink_muted))
                                    .child("当前驱动未上报可选模型列表"),
                            )
                        })
                        .children(avail_models.into_iter().enumerate().map(|(mi, (mid, mname))| {
                            div()
                                .id(SharedString::from(format!("ag-mod-opt-{mi}")))
                                .cursor_pointer()
                                .h(px(28.))
                                .px(px(8.))
                                .rounded(px(5.))
                                .h_flex()
                                .items_center()
                                .text_size(px(12.))
                                .text_color(c(p.ink_secondary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.agent_model_menu_open = false;
                                    this.set_agent_session_config("model", None, mid.clone(), cx);
                                }))
                                .child(mname)
                        })),
                )
            });

        // 5. 对话主体（CLI 终端面板 或 Agent 极简消息流）
        let stage_body: AnyElement = if self.agent_tab == AgentPaneTab::Cli {
            let cmd_preview = self
                .agent_terminal_spec
                .as_ref()
                .map(|ts| {
                    ts["display_command"]
                        .as_str()
                        .or_else(|| ts["command_line"].as_str())
                        .or_else(|| ts["command"].as_str())
                        .map(str::to_owned)
                        .unwrap_or_else(|| "$ 尚未获取到驱动终端命令".into())
                })
                .unwrap_or_else(|| format!("$ 等待加载 {active_drv_name} 原生 CLI 命令…"));
            let cmd_cp = cmd_preview.clone();
            div()
                .flex_1()
                .min_h_0()
                .p(px(14.))
                .v_flex()
                .gap(px(10.))
                .child(
                    div()
                        .rounded(px(8.))
                        .bg(c(p.recess))
                        .border_1()
                        .border_color(c(p.border))
                        .p(px(12.))
                        .child(selectable_code_block("cli-cmd-code", "sh", &cmd_preview)),
                )
                .child(
                    div()
                        .h_flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("cli-pop-btn")
                                .flex_1()
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.launch_agent_cli_terminal(true, cx);
                                }))
                                .child(btn_mono(Some("terminal"), "弹出原生终端", p).w_full().h(px(28.)).text_size(px(12.))),
                        )
                        .child(
                            div()
                                .id("cli-copy-btn")
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_text(cmd_cp.clone(), "CLI 启动命令", cx);
                                }))
                                .child(btn_outline(Some("copy"), "复制", p).h(px(28.)).text_size(px(12.))),
                        ),
                )
                .overflow_y_scrollbar()
                .into_any_element()
        } else {
            div()
                .id("author-agent-chat-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(14.))
                .py(px(14.))
                .v_flex()
                .gap(px(16.))
                .track_scroll(&self.agent_scroll)
                .vertical_scrollbar(&self.agent_scroll)
                .when(self.agent_messages.is_empty(), |d| {
                    d.child(
                        div()
                            .py(px(40.))
                            .v_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(lucide_icon("bot", 20.0, p.ink_muted))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_medium()
                                    .text_color(c(p.ink_secondary))
                                    .child("新会话"),
                            )
                            .child(
                                div()
                                    .max_w(px(260.))
                                    .text_center()
                                    .text_size(px(12.))
                                    .line_height(px(18.5))
                                    .text_color(c(p.ink_muted))
                                    .child("直接用大白话告诉我你想改哪一步、换什么题材或调整什么规则，所有参数和档案我都会自动帮你改好。"),
                            )
                            .child(
                                div()
                                    .mt(px(6.))
                                    .flex()
                                    .flex_wrap()
                                    .justify_center()
                                    .gap(px(6.))
                                    .children(["用白话介绍这套流程", "帮我优化当前这一步", "帮我换个高流量题材方向"].into_iter().enumerate().map(|(qi, qt)| {
                                        div()
                                            .id(SharedString::from(format!("ag-quick-{qi}")))
                                            .cursor_pointer()
                                            .h(px(26.))
                                            .px(px(10.))
                                            .rounded(px(6.))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .h_flex()
                                            .items_center()
                                            .text_size(px(11.5))
                                            .text_color(c(p.ink_secondary))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.send_agent_prompt(Some(qt.to_owned()), window, cx);
                                            }))
                                            .child(qt)
                                    })),
                            ),
                    )
                })
                .children(
                    self.agent_messages
                        .iter()
                        .enumerate()
                        .map(|(mi, m)| self.render_clean_agent_msg(mi, m, &active_drv_name, cx)),
                )
                .when(self.agent_streaming, |d| {
                    d.child(
                        div()
                            .v_flex()
                            .gap(px(6.))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(12.))
                                    .text_color(c(p.ink_muted))
                                    .child(lucide_icon("loader-circle", 13.0, p.ink_muted))
                                    .child(format!("{active_drv_name} 正在思考…")),
                            )
                            .when(!self.agent_live_tools.is_empty(), |x| {
                                x.children(self.agent_live_tools.iter().map(|(tn, st)| {
                                    div()
                                        .h(px(26.))
                                        .px(px(8.))
                                        .rounded(px(6.))
                                        .bg(c(p.recess))
                                        .h_flex()
                                        .items_center()
                                        .justify_between()
                                        .text_size(px(11.))
                                        .child(div().text_color(c(p.ink_secondary)).child(tn.clone()))
                                        .child(div().text_color(c(p.ink_muted)).child(st.clone()))
                                }))
                            }),
                    )
                })
                .into_any_element()
        };

        // 6. 底部极简圆角输入卡（对齐 `AgentDrawer.tsx` composer）
        let slash_popover = if self.agent_slash_open && self.agent_tab == AgentPaneTab::Agent {
            let cmds: Vec<(String, String)> = if !self.agent_commands.is_empty() {
                self.agent_commands
                    .iter()
                    .take(8)
                    .filter_map(|c| {
                        let name = c["name"].as_str().or_else(|| c["command"].as_str())?;
                        let desc = c["description"].as_str().unwrap_or("");
                        let cmd_s = if name.starts_with('/') {
                            name.to_owned()
                        } else {
                            format!("/{name}")
                        };
                        Some((cmd_s, desc.to_owned()))
                    })
                    .collect()
            } else {
                vec![
                    ("/usage".into(), "查看当前用量".into()),
                    ("/sessions".into(), "列出历史会话".into()),
                    ("/model".into(), "查看或切换模型".into()),
                ]
            };
            Some(
                div()
                    .mb(px(6.))
                    .p(px(4.))
                    .rounded(px(8.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border_strong))
                    .v_flex()
                    .gap(px(2.))
                    .children(cmds.into_iter().enumerate().map(|(si, (cmd, desc))| {
                        let cmd_c = cmd.clone();
                        div()
                            .id(SharedString::from(format!("ag-sl-{si}")))
                            .cursor_pointer()
                            .h(px(28.))
                            .px(px(8.))
                            .rounded(px(5.))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.agent_slash_open = false;
                                this.send_agent_prompt(Some(cmd_c.clone()), window, cx);
                            }))
                            .child(div().text_size(px(12.)).text_color(c(p.ink)).child(cmd))
                            .child(div().truncate().text_size(px(11.)).text_color(c(p.ink_muted)).child(desc))
                    })),
            )
        } else {
            None
        };

        let composer = div()
            .flex_shrink_0()
            .px(px(12.))
            .pb(px(12.))
            .v_flex()
            .when_some(slash_popover, |d, pop| d.child(pop))
            .child(
                div()
                    .rounded(px(12.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    // 已拾取引用/附件芯片条
                    .when(
                        self.picked_context.is_some()
                            || !self.pending_annotation_ids.is_empty()
                            || !self.pending_attachments.is_empty(),
                        |d| {
                            d.child(
                                div()
                                    .px(px(10.))
                                    .pt(px(8.))
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(4.))
                                    .when_some(self.picked_context.clone(), |x, (lbl, _)| {
                                        x.child(
                                            div()
                                                .h(px(22.))
                                                .px(px(7.))
                                                .rounded(px(5.))
                                                .bg(c(p.recess))
                                                .h_flex()
                                                .items_center()
                                                .gap(px(5.))
                                                .text_size(px(11.))
                                                .text_color(c(p.ink_secondary))
                                                .child(lbl)
                                                .child(
                                                    div()
                                                        .id("clr-picked")
                                                        .cursor_pointer()
                                                        .text_color(c(p.ink_muted))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.picked_context = None;
                                                            cx.notify();
                                                        }))
                                                        .child("×"),
                                                ),
                                        )
                                    })
                                    .when(!self.pending_attachments.is_empty(), |x| {
                                        x.child(
                                            div()
                                                .h(px(22.))
                                                .px(px(7.))
                                                .rounded(px(5.))
                                                .bg(c(p.recess))
                                                .h_flex()
                                                .items_center()
                                                .gap(px(5.))
                                                .text_size(px(11.))
                                                .text_color(c(p.ink_secondary))
                                                .child(format!("{} 个附件", self.pending_attachments.len()))
                                                .child(
                                                    div()
                                                        .id("clr-atts")
                                                        .cursor_pointer()
                                                        .text_color(c(p.ink_muted))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.pending_attachments.clear();
                                                            cx.notify();
                                                        }))
                                                        .child("×"),
                                                ),
                                        )
                                    }),
                            )
                        },
                    )
                    .child(div().px(px(8.)).pt(px(6.)).child(Input::new(&self.agent_prompt_input)))
                    .child(
                        div()
                            .px(px(8.))
                            .py(px(6.))
                            .h_flex()
                            .items_center()
                            .gap(px(4.))
                            .child(
                                div()
                                    .id("ag-slash-btn")
                                    .cursor_pointer()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .rounded(px(5.))
                                    .when(self.agent_slash_open, |d| d.bg(c(p.surface_soft)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.))
                                    .text_color(c(p.ink_muted))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.agent_slash_open = !this.agent_slash_open;
                                        cx.notify();
                                    }))
                                    .child("/"),
                            )
                            .child(
                                div()
                                    .id("ag-attach-btn")
                                    .cursor_pointer()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .rounded(px(5.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pick_agent_attachment(cx);
                                    }))
                                    .child(lucide_icon("upload", 12.5, p.ink_muted)),
                            )
                            .child(
                                div()
                                    .id("ag-perm-toggle")
                                    .cursor_pointer()
                                    .h(px(22.))
                                    .px(px(6.))
                                    .rounded(px(5.))
                                    .h_flex()
                                    .items_center()
                                    .text_size(px(10.5))
                                    .text_color(c(p.ink_muted))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_agent_permission(cx);
                                    }))
                                    .child(if self.agent_perm_mode == "safe_tune" {
                                        "安全微调"
                                    } else {
                                        "卡带开发"
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(c(p.ink_muted))
                                    .child(format!("上下文 · {context_label}")),
                            )
                            .when(self.agent_streaming, |d| {
                                d.child(
                                    div()
                                        .id("ag-cancel-btn")
                                        .cursor_pointer()
                                        .h(px(24.))
                                        .px(px(8.))
                                        .rounded(px(6.))
                                        .bg(c(p.err_soft))
                                        .h_flex()
                                        .items_center()
                                        .text_size(px(11.))
                                        .text_color(c(p.err))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.cancel_agent_prompt(cx);
                                        }))
                                        .child("停止"),
                                )
                            })
                            .when(!self.agent_streaming, |d| {
                                d.child(
                                    div()
                                        .id("ag-send-btn")
                                        .cursor_pointer()
                                        .w(px(24.))
                                        .h(px(24.))
                                        .rounded(px(6.))
                                        .bg(c(p.cta_bg))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.send_agent_prompt(None, window, cx);
                                        }))
                                        .child(lucide_icon("arrow-up", 13.0, p.cta_fg)),
                                )
                            }),
                    ),
            );

        let mut root_drawer = div()
            .h_full()
            .overflow_hidden()
            .bg(c(p.rail))
            .border_l_1()
            .border_color(c(p.border))
            .v_flex();
        if self.agent_fullscreen {
            root_drawer = root_drawer.flex_1().min_w_0();
        } else {
            root_drawer = root_drawer.w(px(360.));
        }

        root_drawer
            .child(header)
            .child(sessions_bar)
            .child(driver_strip)
            .child(sub_popovers)
            // 权限审批待确认卡
            .when_some(self.agent_pending_perm.clone(), |d, perm| {
                let req_id = perm["request_id"].as_str().unwrap_or("").to_owned();
                let title = perm["title"].as_str().unwrap_or("代理请求权限确认").to_owned();
                let opts: Vec<(String, String)> = perm["options"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|o| {
                                let id = o["option_id"].as_str().or_else(|| o["id"].as_str())?;
                                let name = o["name"].as_str().or_else(|| o["label"].as_str()).unwrap_or(id);
                                Some((id.to_owned(), name.to_owned()))
                            })
                            .collect()
                    })
                    .filter(|v: &Vec<(String, String)>| !v.is_empty())
                    .unwrap_or_else(|| {
                        vec![
                            ("allow_once".into(), "允许本次".into()),
                            ("reject_once".into(), "拒绝".into()),
                        ]
                    });
                d.child(
                    div()
                        .mx(px(12.))
                        .mt(px(8.))
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(c(p.surface))
                        .border_1()
                        .border_color(c(p.warn_border))
                        .v_flex()
                        .gap(px(8.))
                        .child(div().text_size(px(12.)).font_semibold().text_color(c(p.warn)).child(title))
                        .child(div().h_flex().gap(px(6.)).children(opts.into_iter().enumerate().map(
                            |(oi, (oid, olbl))| {
                                let rid_c = req_id.clone();
                                div()
                                    .id(SharedString::from(format!("perm-opt-{oi}")))
                                    .flex_1()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.reply_agent_permission(rid_c.clone(), oid.clone(), cx);
                                    }))
                                    .child(if oi == 0 {
                                        btn_mono(None, olbl, p).w_full().h(px(26.)).text_size(px(11.5))
                                    } else {
                                        btn_outline(None, olbl, p).w_full().h(px(26.)).text_size(px(11.5))
                                    })
                            },
                        ))),
                )
            })
            .child(stage_body)
            .child(composer)
    }

    fn render_clean_agent_msg(
        &self,
        mi: usize,
        m: &Value,
        driver_name: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let role = m["role"].as_str().unwrap_or("assistant");
        let text = m["text"].as_str().unwrap_or("").trim().to_owned();
        if role == "user" {
            return div()
                .rounded(px(8.))
                .bg(c(p.surface))
                .border_1()
                .border_color(c(p.border))
                .px(px(12.))
                .py(px(10.))
                .text_size(px(12.5))
                .text_color(c(p.ink))
                .child(text);
        }
        let thinking = m["thinking"].as_str().unwrap_or("").trim().to_owned();
        let tools = m["tools"]
            .as_array()
            .or_else(|| m["tool_calls"].as_array())
            .cloned()
            .unwrap_or_default();
        let rich_card = m.get("rich_card").filter(|rc| rc.is_object()).cloned();
        let step_ref = m["step_id"].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
        let trial_ref = m["trial_id"].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
        let inline_imgs: Vec<String> = self
            .resolved_chat_media
            .iter()
            .filter(|(raw, abs)| text.contains(raw.as_str()) && std::path::Path::new(abs).is_file())
            .map(|(_, abs)| abs.clone())
            .take(4)
            .collect();

        div()
            .v_flex()
            .gap(px(8.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .text_color(c(p.ink_muted))
                    .child(lucide_icon("bot", 12.0, p.ink_muted))
                    .child(driver_name.to_owned()),
            )
            .when(!thinking.is_empty(), |d| {
                let short_th: String = thinking.chars().take(360).collect();
                d.child(
                    div()
                        .relative()
                        .rounded(px(6.))
                        .bg(c(p.recess))
                        .pl(px(12.))
                        .pr(px(10.))
                        .py(px(7.))
                        .text_size(px(11.5))
                        .text_color(c(p.ink_muted))
                        .child(left_bar(6.0, 0.0, 2.0, p.border_strong))
                        .child(short_th),
                )
            })
            .children(tools.into_iter().take(8).map(|tc| {
                let tn = tc["title"]
                    .as_str()
                    .or_else(|| tc["name"].as_str())
                    .unwrap_or("tool")
                    .to_owned();
                let st = tc["status"].as_str().unwrap_or("done").to_owned();
                div()
                    .h(px(26.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .bg(c(p.recess))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.))
                    .child(div().truncate().text_color(c(p.ink_secondary)).child(tn))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(4.))
                            .child(lucide_icon("check", 11.0, p.ok))
                            .child(div().text_color(c(p.ink_muted)).child(st)),
                    )
            }))
            .when_some(rich_card, |d, rc| {
                d.child(self.render_obsidian_slash_card(mi, &rc, cx))
            })
            .when(!text.is_empty(), |d| {
                d.child(selectable_markdown(SharedString::from(format!("ag-md-{mi}")), text))
            })
            .when(!inline_imgs.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap(px(6.)).children(
                    inline_imgs.into_iter().enumerate().map(|(ii, ip)| {
                        let ip_full = ip.clone();
                        div()
                            .id(SharedString::from(format!("chat-img-{mi}-{ii}")))
                            .cursor_pointer()
                            .w(px(132.))
                            .h(px(84.))
                            .rounded(px(6.))
                            .overflow_hidden()
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.gallery_frame))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.active_modal = AuthorModal::ImageFullscreen {
                                    title: "对话附图预览".into(),
                                    path: ip_full.clone(),
                                };
                                cx.notify();
                            }))
                            .child(
                                img(PathBuf::from(&ip))
                                    .w_full()
                                    .h_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                    }),
                ))
            })
            .when(step_ref.is_some() || trial_ref.is_some(), |d| {
                d.child(
                    div()
                        .h_flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .when_some(step_ref, |x, sid| {
                            let sid_c = sid.clone();
                            x.child(
                                div()
                                    .id(SharedString::from(format!("msg-jump-step-{mi}")))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(idx) = this
                                            .metro_nodes
                                            .iter()
                                            .position(|n| n.id == sid_c)
                                        {
                                            this.selected_step_idx = idx;
                                            this.focus_canvas_on_step(idx);
                                            this.load_selected_step_trial(cx);
                                            cx.notify();
                                        }
                                    }))
                                    .child(btn_outline(Some("arrow-right"), format!("定位步骤 {sid}"), p).h(px(22.)).px(px(7.)).text_size(px(11.))),
                            )
                        })
                        .when_some(trial_ref, |x, tid| {
                            let tid_c = tid.clone();
                            x.child(
                                div()
                                    .id(SharedString::from(format!("msg-jump-tr-{mi}")))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.dock_tab = AuthorDockTab::Trial;
                                        this.prefs.author_logs_collapsed = false;
                                        this.open_trial_by_id(&tid_c, cx);
                                    }))
                                    .child(btn_outline(Some("play"), format!("查看试跑 #{tid}"), p).h(px(22.)).px(px(7.)).text_size(px(11.))),
                            )
                        }),
                )
            })
    }

    /// 完整渲染后端 `agent_host` 全部 6 种 `/slash` 富卡片（Obsidian 极简风格）。
    fn render_obsidian_slash_card(
        &self,
        mi: usize,
        rc: &Value,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let kind = rc["kind"].as_str().unwrap_or("");
        let mut card = div()
            .p(px(10.))
            .rounded(px(8.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border))
            .v_flex()
            .gap(px(6.));

        match kind {
            "usage_card" => {
                let dname = rc["driver_name"].as_str().unwrap_or("Agent");
                let tier = rc["tier_name"].as_str().unwrap_or("默认档位");
                let desc = rc["description"].as_str().unwrap_or("");
                card = card.child(
                    div()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_size(px(12.)).font_semibold().text_color(c(p.ink)).child(format!("{dname} 订阅配额")))
                        .child(div().text_size(px(11.)).text_color(c(p.ok)).child(tier.to_owned())),
                );
                if !desc.is_empty() {
                    card = card.child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child(desc.to_owned()));
                }
                if let (Some(u), Some(s)) = (rc["context_used"].as_u64(), rc["context_size"].as_u64()) {
                    if s > 0 {
                        let pct = ((u as f64 / s as f64) * 100.0).min(100.0);
                        card = card.child(
                            div()
                                .font_family(MONO_FONT)
                                .text_size(px(11.5))
                                .text_color(c(p.ink_secondary))
                                .child(format!("上下文窗口：{u} / {s} ({pct:.1}%)")),
                        );
                    }
                }
                if let Some(groups) = rc["groups"].as_array() {
                    for g in groups {
                        if let Some(gt) = g["title"].as_str().or_else(|| g["name"].as_str()).filter(|s| !s.is_empty()) {
                            card = card.child(div().text_size(px(11.5)).font_semibold().text_color(c(p.ink_secondary)).child(gt.to_owned()));
                        }
                        if let Some(buckets) = g["buckets"].as_array() {
                            for b in buckets {
                                let blbl = b["label"].as_str().or_else(|| b["model"].as_str()).unwrap_or("配额");
                                let rem = b["remaining_pct"].as_f64().or_else(|| b["remaining"].as_f64());
                                let reset = b["reset_in"].as_str().or_else(|| b["reset_at"].as_str()).unwrap_or("");
                                let txt = match rem {
                                    Some(r) => format!("• {blbl}：剩余 {r:.0}% {}", if reset.is_empty() { String::new() } else { format!("({reset})") }),
                                    None => format!("• {blbl} {reset}"),
                                };
                                card = card.child(div().text_size(px(11.5)).text_color(c(p.ink)).child(txt));
                            }
                        }
                    }
                } else if let Some(raw) = rc["raw_text"].as_str().filter(|s| !s.trim().is_empty()) {
                    card = card.child(selectable_code_block(SharedString::from(format!("rc-use-{mi}")), "text", raw));
                }
            }
            "sessions_card" => {
                let drv_id = rc["driver_id"].as_str().unwrap_or(&self.active_driver_id).to_owned();
                let cf_list = rc["cf_sessions"].as_array().cloned().unwrap_or_default();
                let native_list = rc["native_sessions"].as_array().cloned().unwrap_or_default();
                card = card.child(div().text_size(px(12.)).font_semibold().text_color(c(p.ink)).child("历史会话与驱动原生会话"));
                for (si, s) in cf_list.into_iter().take(6).enumerate() {
                    let sid = s["session_id"].as_str().unwrap_or("").to_owned();
                    let title = s["title"].as_str().or_else(|| s["last_user_message"].as_str()).unwrap_or(&sid).to_owned();
                    let sid_c = sid.clone();
                    card = card.child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.))
                            .child(div().truncate().text_size(px(11.5)).text_color(c(p.ink)).child(format!("CF · {title}")))
                            .child(
                                div()
                                    .id(SharedString::from(format!("rc-cf-{mi}-{si}")))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.resume_agent_session(sid_c.clone(), false, cx);
                                    }))
                                    .child(btn_outline(None, "续接", p).h(px(22.)).px(px(7.)).text_size(px(11.))),
                            ),
                    );
                }
                for (ni, ns) in native_list.into_iter().take(6).enumerate() {
                    let nsid = ns["session_id"].as_str().or_else(|| ns["id"].as_str()).unwrap_or("").to_owned();
                    let ntitle = ns["title"].as_str().or_else(|| ns["summary"].as_str()).unwrap_or(&nsid).to_owned();
                    let drv_c = drv_id.clone();
                    let ntitle_c = ntitle.clone();
                    card = card.child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.))
                            .child(div().truncate().text_size(px(11.5)).text_color(c(p.ink_secondary)).child(format!("原生 · {ntitle}")))
                            .child(
                                div()
                                    .id(SharedString::from(format!("rc-nat-{mi}-{ni}")))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.attach_native_agent_session(drv_c.clone(), nsid.clone(), Some(ntitle_c.clone()), cx);
                                    }))
                                    .child(btn_mono(None, "接入", p).h(px(22.)).px(px(7.)).text_size(px(11.))),
                            ),
                    );
                }
            }
            "config_card" => {
                let focus = rc["focus"].as_str().unwrap_or("model").to_owned();
                let meta = &rc["session_meta"];
                card = card.child(div().text_size(px(12.)).font_semibold().text_color(c(p.ink)).child(format!("实时热切换 ({focus})")));
                if let Some(note) = rc["note"].as_str().filter(|s| !s.is_empty()) {
                    card = card.child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child(note.to_owned()));
                }
                let models = meta["models"].as_array().or_else(|| meta["available_models"].as_array()).cloned().unwrap_or_default();
                let modes = meta["modes"].as_array().or_else(|| meta["available_modes"].as_array()).cloned().unwrap_or_default();
                let items = if focus == "mode" && !modes.is_empty() { modes } else { models };
                if !items.is_empty() {
                    let kind_c = focus.clone();
                    card = card.child(div().flex().flex_wrap().gap(px(5.)).children(
                        items.into_iter().enumerate().map(|(ci, it)| {
                            let val = it["id"].as_str().or_else(|| it["value"].as_str()).or_else(|| it.as_str()).unwrap_or("").to_owned();
                            let lbl = it["name"].as_str().or_else(|| it["label"].as_str()).unwrap_or(&val).to_owned();
                            let k_click = kind_c.clone();
                            div()
                                .id(SharedString::from(format!("rc-cfg-{mi}-{ci}")))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_agent_session_config(&k_click, None, val.clone(), cx);
                                }))
                                .child(btn_outline(None, lbl, p).h(px(24.)).px(px(8.)).text_size(px(11.)))
                        }),
                    ));
                }
            }
            "auth_card" => {
                let action = rc["action"].as_str().unwrap_or("auth");
                let cmd_line = rc["command_line"].as_str().unwrap_or("").to_owned();
                let note = rc["note"].as_str().or_else(|| rc["detail"].as_str()).unwrap_or("").to_owned();
                card = card.child(div().text_size(px(12.)).font_semibold().text_color(c(p.ink)).child(format!("认证操作 · {action}")));
                if !note.is_empty() {
                    card = card.child(div().text_size(px(11.5)).text_color(c(p.ink_secondary)).child(note));
                }
                if !cmd_line.is_empty() {
                    let cp = cmd_line.clone();
                    card = card
                        .child(selectable_code_block(SharedString::from(format!("rc-auth-{mi}")), "sh", &cmd_line))
                        .child(
                            div()
                                .id(SharedString::from(format!("rc-auth-cp-{mi}")))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_text(cp.clone(), "登录命令", cx);
                                }))
                                .child(btn_outline(Some("copy"), "复制登录命令", p).h(px(24.)).text_size(px(11.))),
                        );
                }
            }
            "status_card" => {
                let dname = rc["driver_name"].as_str().unwrap_or("");
                let rpath = rc["resolved_path"].as_str().unwrap_or("内置/未定位");
                let cid = rc["card_id"].as_str().unwrap_or("");
                let auth_txt = rc["auth_status_text"].as_str().unwrap_or("");
                card = card
                    .child(div().text_size(px(12.)).font_semibold().text_color(c(p.ink)).child(format!("运行状态 · {dname}")))
                    .child(div().text_size(px(11.5)).text_color(c(p.ink_secondary)).child(format!("可执行路径：{rpath}")))
                    .child(div().text_size(px(11.5)).text_color(c(p.ink_secondary)).child(format!("当前卡带：{cid}")));
                if !auth_txt.is_empty() {
                    card = card.child(div().text_size(px(11.5)).text_color(c(p.ok)).child(auth_txt.to_owned()));
                }
            }
            _ => {
                card = card.child(crate::human_view::render_human_json_cards(
                    &format!("rc-human-{mi}"),
                    rc,
                    p,
                    None,
                ));
            }
        }
        card
    }

    // =========================================================================
    // 1:1 统一 Obsidian 弹窗体系（对齐 `设计台.zip/src/app/Modals.tsx`）
    // =========================================================================

    fn modal_shell(
        &self,
        width: f32,
        title: impl Into<SharedString>,
        subtitle: Option<String>,
        body: AnyElement,
        footer: Option<Div>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        div()
            .id("author-modal-scrim")
            .absolute()
            .inset_0()
            .bg(rgba(0x040406A8))
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.active_modal = AuthorModal::None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("author-modal-card")
                    .w(px(width))
                    .max_h(px(760.))
                    .rounded(px(14.))
                    .bg(c(p.rail))
                    .border_1()
                    .border_color(c(p.border_strong))
                    .overflow_hidden()
                    .v_flex()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // 顶栏
                    .child(
                        div()
                            .flex_shrink_0()
                            .px(px(20.))
                            .py(px(16.))
                            .border_b_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_start()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .min_w_0()
                                    .v_flex()
                                    .child(
                                        div()
                                            .text_size(px(15.))
                                            .font_semibold()
                                            .text_color(c(p.ink))
                                            .child(title.into()),
                                    )
                                    .when_some(subtitle, |d, sub| {
                                        d.child(
                                            div()
                                                .mt(px(3.))
                                                .text_size(px(12.))
                                                .text_color(c(p.ink_muted))
                                                .child(sub),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id("author-modal-close-x")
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
                                        this.active_modal = AuthorModal::None;
                                        cx.notify();
                                    }))
                                    .child("×"),
                            ),
                    )
                    // 主体
                    .child(div().flex_1().min_h_0().v_flex().child(body))
                    // 可选底栏
                    .when_some(footer, |d, f| {
                        d.child(
                            div()
                                .flex_shrink_0()
                                .px(px(20.))
                                .py(px(12.))
                                .border_t_1()
                                .border_color(c(p.border))
                                .bg(c(p.surface))
                                .h_flex()
                                .items_center()
                                .gap(px(8.))
                                .child(f),
                        )
                    }),
            )
            .into_any_element()
    }

    pub fn render_author_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let modal = self.active_modal.clone();
        match modal {
            AuthorModal::None => div().into_any_element(),
            AuthorModal::DeployExport => self.render_deploy_modal(cx),
            AuthorModal::CardPresetMenu => self.render_switcher_modal(cx),
            AuthorModal::StepInspector { step_idx } => self.render_inspector_modal(step_idx, cx),
            AuthorModal::CodeViewer {
                title,
                path,
                content,
                step_id,
                symbol,
                start_line,
                end_line,
                focus_entry_only,
            } => self.render_code_viewer_modal(
                title,
                path,
                content,
                step_id,
                symbol,
                start_line,
                end_line,
                focus_entry_only,
                cx,
            ),
            AuthorModal::VaultDocs { vault_id, title } => {
                self.render_vault_docs_modal(vault_id, title, cx)
            }
            AuthorModal::VaultDatastore { vault_id, title } => {
                self.render_vault_datastore_modal(vault_id, title, window, cx)
            }
            AuthorModal::VaultMedia { vault_id, title } => {
                self.render_vault_media_modal(vault_id, title, cx)
            }
            AuthorModal::CardEnterpriseAudit { loading, report } => {
                self.render_audit_modal(loading, report, cx)
            }
            AuthorModal::RuntimeMirror => self.render_runtime_mirror_modal(cx),
            AuthorModal::Settings => self.render_author_settings_modal(cx),
            AuthorModal::NewCard => self.render_new_card_modal(cx),
            AuthorModal::ConfirmDeleteCard { card_id, title } => {
                self.render_delete_card_modal(card_id, title, cx)
            }
            AuthorModal::CommandPalette => self.render_command_palette_modal(cx),
            AuthorModal::ImageFullscreen { title, path } => {
                self.render_image_fullscreen_modal(title, path, cx)
            }
            AuthorModal::PresetCompilePreview { title, content } => {
                self.render_compile_preview_modal(title, content, cx)
            }
        }
    }

    /// 1:1 还原 `Modals.tsx` `DeployModal`（草稿校验 2 列网格 + 零停机热部署绿条卡 + 导出 .cfcard 紫条卡）。
    fn render_deploy_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let card_title = self.card_json["title"]
            .as_str()
            .unwrap_or(&self.selected_card_id);
        let preset_name = self
            .current_preset_value()
            .and_then(|pr| pr["name"].as_str())
            .unwrap_or("默认预设");
        let val_ok = self
            .validate_report
            .as_ref()
            .and_then(|v| v["valid"].as_bool().or_else(|| v["ok"].as_bool()))
            .unwrap_or(self.validate_report.is_none());
        let val_digest: String = self
            .validate_report
            .as_ref()
            .and_then(|v| v["digest"].as_str())
            .unwrap_or("")
            .chars()
            .take(18)
            .collect();
        let val_err = self
            .validate_report
            .as_ref()
            .and_then(|v| {
                v["error"]["message"]
                    .as_str()
                    .or_else(|| v["error"].as_str())
            })
            .unwrap_or("")
            .to_owned();
        let deploy_done = self
            .deploy_report
            .as_ref()
            .is_some_and(|d| {
                d["ok"].as_bool().unwrap_or(false)
                    || d["deployed"].as_bool().unwrap_or(false)
                    || d["package_path"].as_str().is_some()
                    || d["target_dir"].as_str().is_some()
            });
        let deploy_msg = self
            .deploy_report
            .as_ref()
            .and_then(|d| {
                d["package_path"]
                    .as_str()
                    .or_else(|| d["target_dir"].as_str())
                    .or_else(|| d["message"].as_str())
            })
            .unwrap_or("已同步到运行台版本槽")
            .to_owned();
        let step_cnt = self.metro_nodes.len();
        let slot_cnt = self
            .effective_inputs
            .len()
            .max(
                self.current_catalog_card()
                    .and_then(|c| c["inputs"].as_array())
                    .map(|a| a.len())
                    .unwrap_or(0),
            );
        let checks = [
            (
                "拓扑校验",
                if !val_digest.is_empty() {
                    format!("{step_cnt} 步无环 · #{val_digest}")
                } else {
                    format!("{step_cnt} 步无环 · 无悬空输入")
                },
                val_ok,
            ),
            ("插槽契约", format!("{slot_cnt} 项已声明 · 共享 {} 项", self.shared_arcs.len()), val_ok),
            ("停顿口", format!("{} 处人工放行节点", self.pause_steps.len()), true),
            ("草稿状态", if self.dirty_preset { "部署前自动保存修改".into() } else { "草稿已同步".into() }, true),
        ];

        let body = div()
            .p(px(20.))
            .v_flex()
            .gap(px(18.))
            .child(
                div()
                    .v_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(12.5)).font_semibold().text_color(c(p.ink)).child("草稿校验"))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_size(px(11.5))
                                    .text_color(c(if val_ok { p.ok } else { p.err }))
                                    .child(lucide_icon(if val_ok { "check" } else { "triangle-alert" }, 12.5, if val_ok { p.ok } else { p.err }))
                                    .child(if val_ok {
                                        "校验通过".into()
                                    } else if !val_err.is_empty() {
                                        val_err.clone()
                                    } else {
                                        "校验未通过".into()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .overflow_hidden()
                            .v_flex()
                            .children(checks.chunks(2).enumerate().map(|(ri, row)| {
                                div()
                                    .when(ri > 0, |d| d.border_t_1().border_color(c(p.border)))
                                    .h_flex()
                                    .children(row.iter().enumerate().map(|(ci, (k, v, ok))| {
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .when(ci > 0, |d| d.border_l_1().border_color(c(p.border)))
                                            .px(px(14.))
                                            .py(px(10.))
                                            .h_flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .child(lucide_icon(
                                                if *ok { "check" } else { "triangle-alert" },
                                                12.0,
                                                if *ok { p.ok } else { p.err },
                                            ))
                                            .child(div().text_size(px(12.5)).text_color(c(p.ink)).child(*k))
                                            .child(div().truncate().text_size(px(12.)).text_color(c(p.ink_muted)).child(v.clone()))
                                    }))
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .gap(px(12.))
                    // 左卡：零停机热部署（绿条）
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .rounded(px(12.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .pl(px(18.))
                            .pr(px(16.))
                            .py(px(16.))
                            .v_flex()
                            .gap(px(10.))
                            .child(left_bar(16.0, 0.0, 3.0, p.ok))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(lucide_icon("zap", 15.0, p.ink_secondary))
                                    .child(div().text_size(px(13.5)).font_semibold().text_color(c(p.ink)).child("零停机热部署到运行台")),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(c(p.ink_muted))
                                    .child("将当前卡带草稿同步发布到运行台版本槽，不中断正在值班的房间。"),
                            )
                            .when(deploy_done, |d| {
                                d.child(
                                    div()
                                        .px(px(10.))
                                        .py(px(6.))
                                        .rounded(px(6.))
                                        .bg(c(p.ok_soft))
                                        .truncate()
                                        .text_size(px(12.))
                                        .text_color(c(p.ok))
                                        .child(format!("✓ {deploy_msg}")),
                                )
                            })
                            .child(
                                div()
                                    .id("deploy-runtime-exec")
                                    .mt_auto()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.execute_deploy_to_runtime(cx);
                                    }))
                                    .child(btn_mono(Some("zap"), "热部署到运行台", p).w_full().h(px(32.))),
                            ),
                    )
                    // 右卡：导出 .cfcard（紫条）
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .rounded(px(12.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .pl(px(18.))
                            .pr(px(16.))
                            .py(px(16.))
                            .v_flex()
                            .gap(px(10.))
                            .child(left_bar(16.0, 0.0, 3.0, p.violet))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(lucide_icon("upload", 15.0, p.ink_secondary))
                                    .child(div().text_size(px(13.5)).font_semibold().text_color(c(p.ink)).child("导出 .cfcard 单文件分享包")),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(c(p.ink_muted))
                                    .child("单文件打包全部步骤源码、插槽与预设，密钥自动脱敏，可直接导入任意运行台。"),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .px(px(10.))
                                    .py(px(7.))
                                    .rounded(px(6.))
                                    .bg(c(p.recess))
                                    .child(
                                        div()
                                            .truncate()
                                            .font_family(MONO_FONT)
                                            .text_size(px(11.5))
                                            .text_color(c(p.ink_secondary))
                                            .child(format!("{}@{preset_name}.cfcard", self.selected_card_id)),
                                    ),
                            )
                            .child(
                                div()
                                    .id("deploy-export-pkg")
                                    .mt_auto()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.execute_export_package(cx);
                                    }))
                                    .child(btn_outline(Some("upload"), "导出 .cfcard", p).w_full().h(px(32.))),
                            ),
                    ),
            )
            .overflow_y_scrollbar()
            .into_any_element();

        let footer = div()
            .w_full()
            .h_flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .id("deploy-enterprise-audit")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_card_enterprise_audit(cx);
                    }))
                    .child(btn_outline(Some("shield-check"), "部署前整链企业体检", p).h(px(28.)).text_size(px(12.))),
            )
            .child(
                div()
                    .id("deploy-close-btn")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_modal = AuthorModal::None;
                        cx.notify();
                    }))
                    .child(btn_outline(None, "关闭", p).h(px(28.))),
            );

        self.modal_shell(
            780.0,
            "部署 / 分享",
            Some(format!("{card_title} · {preset_name}")),
            body,
            Some(footer),
            cx,
        )
    }

    /// 1:1 还原 `Modals.tsx` `SwitcherModal`（左 280px 卡带列 + 右预设单选与人类可读 Diff）。
    fn render_switcher_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let cur_preset = self.current_working_preset_snapshot();
        let inspect_pid = self
            .preset_diff_inspect_id
            .as_deref()
            .unwrap_or(&self.selected_preset_id);
        let inspect_preset = self
            .presets
            .iter()
            .find(|pr| pr["id"].as_str() == Some(inspect_pid))
            .cloned();
        let diff_rep = inspect_preset.as_ref().map(|target| {
            compute_preset_human_diff(&cur_preset, target, self.xray_json.as_ref())
        });
        let tone_bars = [p.ok, p.violet, p.info, p.warn];

        let left_col = div()
            .w(px(280.))
            .flex_shrink_0()
            .h_full()
            .overflow_hidden()
            .border_r_1()
            .border_color(c(p.border))
            .p(px(12.))
            .v_flex()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .size_full()
                            .v_flex()
                            .gap(px(3.))
                            .children(self.catalog_cards.iter().enumerate().map(|(ci, card)| {
                                let cid = card["id"].as_str().unwrap_or("").to_owned();
                                let title = card["title"].as_str().unwrap_or(&cid).to_owned();
                                let act = cid == self.selected_card_id;
                                let bar = tone_bars[ci % tone_bars.len()];
                                let cid_c = cid.clone();
                                div()
                                    .id(SharedString::from(format!("sw-card-{ci}")))
                                    .relative()
                                    .cursor_pointer()
                                    .rounded(px(8.))
                                    .py(px(9.))
                                    .pl(px(14.))
                                    .pr(px(10.))
                                    .bg(c(if act { p.surface_soft } else { p.rail }))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if this.selected_card_id != cid_c {
                                            this.load_card(&cid_c, window, cx);
                                        }
                                        cx.notify();
                                    }))
                                    .child(left_bar(9.0, 5.0, 3.0, bar))
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_size(px(12.5))
                                                    .font_semibold()
                                                    .text_color(c(p.ink))
                                                    .child(title),
                                            )
                                            .when(act, |d| {
                                                d.child(div().flex_shrink_0().text_size(px(10.5)).text_color(c(p.ink_muted)).child("编辑中"))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .mt(px(2.))
                                            .truncate()
                                            .font_family(MONO_FONT)
                                            .text_size(px(11.))
                                            .text_color(c(p.ink_muted))
                                            .child(cid),
                                    )
                            }))
                            .overflow_y_scrollbar(),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("sw-new-card")
                            .flex_1()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = AuthorModal::NewCard;
                                cx.notify();
                            }))
                            .child(btn_outline(Some("plus"), "新建卡带", p).w_full().h(px(30.)).text_size(px(12.))),
                    )
                    .child(
                        div()
                            .id("sw-del-card")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let cid = this.selected_card_id.clone();
                                let title = this.card_json["title"].as_str().unwrap_or(&cid).to_owned();
                                this.active_modal = AuthorModal::ConfirmDeleteCard { card_id: cid, title };
                                cx.notify();
                            }))
                            .child(btn_outline(None, "删除", p).h(px(30.)).text_size(px(12.))),
                    ),
            );

        let right_col_inner = div()
            .size_full()
            .p(px(16.))
            .v_flex()
            .gap(px(12.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_medium()
                            .text_color(c(p.ink_muted))
                            .child(format!("预设 · {}", self.presets.len())),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id("sw-compile-preview")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.compile_preview_current_preset(cx);
                                    }))
                                    .child(btn_outline(Some("code"), "编译预览", p).h(px(24.)).text_size(px(11.))),
                            ),
                    ),
            )
            // AI 一键新方案入口（零手动命名/填表负担）
            .child(
                div()
                    .rounded(px(9.))
                    .bg(c(p.accent_soft))
                    .border_1()
                    .border_color(c(p.accent_border))
                    .px(px(12.))
                    .py(px(9.))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .text_color(c(p.ink))
                            .child("想针对新题材再配一套专属方案？直接让 AI 帮你生成"),
                    )
                    .child(
                        div()
                            .id("sw-ai-new-preset")
                            .flex_shrink_0()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.ask_ai_with_context(
                                    "新建方案预设".into(),
                                    json!({"kind": "new_preset", "card_id": this.selected_card_id}),
                                    "请帮我基于当前流程再配一套新的方案预设，我想专门用来做：".into(),
                                    false,
                                    window,
                                    cx,
                                );
                            }))
                            .child(btn_mono(Some("bot"), "让 AI 配一套新方案", p).h(px(26.)).px(px(10.)).text_size(px(11.5))),
                    ),
            )
            // 预设单选列表
            .child(
                div()
                    .v_flex()
                    .gap(px(5.))
                    .children(self.presets.iter().enumerate().map(|(pi, pr)| {
                        let pid = pr["id"].as_str().unwrap_or("").to_owned();
                        let pname = pr["name"].as_str().unwrap_or(&pid).to_owned();
                        let note = pr["purpose"].as_str().unwrap_or("").to_owned();
                        let is_cur = pid == self.selected_preset_id;
                        let is_insp = pid == inspect_pid;
                        let pid_sel = pid.clone();
                        let pr_def = pr.clone();
                        let pid_del = pid.clone();
                        div()
                            .id(SharedString::from(format!("sw-preset-{pi}")))
                            .cursor_pointer()
                            .rounded(px(8.))
                            .px(px(12.))
                            .py(px(9.))
                            .bg(c(if is_insp { p.surface_soft } else { p.surface }))
                            .border_1()
                            .border_color(c(if is_insp { p.ink } else { p.border }))
                            .h_flex()
                            .items_center()
                            .gap(px(10.))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.preset_diff_inspect_id = Some(pid_sel.clone());
                                if this.selected_preset_id != pid_sel {
                                    this.selected_preset_id = pid_sel.clone();
                                    this.apply_selected_preset_inputs(window, cx);
                                    this.rebuild_metro_topology();
                                }
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(14.))
                                    .h(px(14.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(c(if is_cur { p.ink } else { p.ink_muted }))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(is_cur, |d| d.child(div().w(px(6.)).h(px(6.)).rounded_full().bg(c(p.ink)))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .v_flex()
                                    .gap(px(2.))
                                    .child(div().truncate().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child(pname))
                                    .when(!note.is_empty(), |x| {
                                        x.child(div().truncate().text_size(px(11.)).text_color(c(p.ink_muted)).child(note))
                                    }),
                            )
                            .when(is_cur, |d| {
                                d.child(div().flex_shrink_0().text_size(px(11.)).text_color(c(p.ok)).child("使用中"))
                            })
                            .when(!is_cur, |d| {
                                d.child(
                                    div()
                                        .flex_shrink_0()
                                        .h_flex()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("sw-def-{pi}")))
                                                .cursor_pointer()
                                                .text_size(px(11.))
                                                .text_color(c(p.ink_muted))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    this.set_default_preset(pr_def.clone(), window, cx);
                                                }))
                                                .child("设为默认"),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("sw-del-{pi}")))
                                                .cursor_pointer()
                                                .text_size(px(11.))
                                                .text_color(c(p.err))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    cx.stop_propagation();
                                                    this.delete_preset_by_id(pid_del.clone(), window, cx);
                                                }))
                                                .child("删除"),
                                        ),
                                )
                            })
                    })),
            )
            // 差异预览区
            .when_some(diff_rep, |d, rep| {
                let mut changes = Vec::new();
                changes.extend(rep.input_changes);
                changes.extend(rep.bypass_changes);
                changes.extend(rep.pause_changes);
                changes.extend(rep.strategy_changes);
                d.child(
                    div()
                        .v_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(c(p.ink_muted))
                                .child(format!("差异 · {} → {}", rep.base_name, rep.target_name)),
                        )
                        .child(
                            div()
                                .rounded(px(8.))
                                .bg(c(p.recess))
                                .p(px(10.))
                                .v_flex()
                                .gap(px(4.))
                                .when(changes.is_empty(), |x| {
                                    x.child(div().text_size(px(12.)).text_color(c(p.ink_muted)).child(rep.one_liner))
                                })
                                .children(changes.into_iter().take(6).map(|line| {
                                    div().text_size(px(12.)).text_color(c(p.ink_secondary)).child(line)
                                })),
                        ),
                )
            })
            .overflow_y_scrollbar();

        let right_col = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(right_col_inner);

        let body = div()
            .h(px(460.))
            .overflow_hidden()
            .flex()
            .flex_row()
            .items_stretch()
            .child(left_col)
            .child(right_col)
            .into_any_element();

        let footer = div()
            .w_full()
            .h_flex()
            .items_center()
            .justify_between()
            .child(div().text_size(px(12.)).text_color(c(p.ink_muted)).child("预设只覆盖插槽取值，不改动步骤源码"))
            .child(
                div()
                    .id("sw-done-btn")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_modal = AuthorModal::None;
                        cx.notify();
                    }))
                    .child(btn_mono(None, "完成", p).h(px(28.))),
            );

        self.modal_shell(
            860.0,
            "卡带与预设",
            Some("切换正在编辑的卡带，或管理当前卡带的插槽预设".into()),
            body,
            Some(footer),
            cx,
        )
    }

    /// 深度白话「步骤详解」弹窗：一眼看懂 ①拿到什么原料 ②内部做哪几件事 ③交出什么成品，外加白话参与开关与 AI 改写入口。
    fn render_inspector_modal(&self, step_idx: usize, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let Some(node) = self.metro_nodes.get(step_idx).cloned() else {
            return div().into_any_element();
        };
        let steps_xray = self.xray_json.as_ref().and_then(|x| {
            x.get("steps")
                .filter(|v| v.is_object())
                .or_else(|| x["slots"].get("steps"))
        });
        let meta = steps_xray.and_then(|m| m.get(&node.id));
        let summary = meta
            .and_then(|m| m["summary"].as_str())
            .unwrap_or("按流程契约自动执行这一步，并将结果稳定交给下一步。")
            .to_owned();
        let vibe_guidance = meta
            .and_then(|m| m["vibe_guidance"].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let internal_flow = meta
            .and_then(|m| m["internal_flow"].as_array())
            .cloned()
            .unwrap_or_default();
        let modes = meta
            .and_then(|m| m["modes"].as_array())
            .cloned()
            .unwrap_or_default();
        let cur_mode = self
            .current_preset_value()
            .and_then(|pr| pr["steps"][&node.id]["mode"].as_str())
            .unwrap_or("")
            .to_owned();
        let input_meta = self
            .xray_json
            .as_ref()
            .and_then(|x| x["input_meta"].as_object());

        // 解析挂载到本步的外挂资料仓（可直接点击打开！）
        let step_vaults: Vec<(String, String, String, String)> = self
            .xray_json
            .as_ref()
            .and_then(|x| {
                x["attached_vaults"]
                    .as_array()
                    .or_else(|| x["vaults"].as_array())
            })
            .map(|arr| {
                arr.iter()
                    .filter(|v| {
                        v["attached_to_step"]
                            .as_str()
                            .or_else(|| v["step_id"].as_str())
                            == Some(node.id.as_str())
                    })
                    .map(|v| {
                        let vid = v["id"].as_str().unwrap_or("").to_owned();
                        let vtitle = v["title"].as_str().unwrap_or(&vid).to_owned();
                        let vdesc = v["description"].as_str().unwrap_or("").to_owned();
                        let raw_k = v["kind"].as_str().unwrap_or("docs").to_ascii_lowercase();
                        let vkind = if raw_k.contains("data") || raw_k.contains("sqlite") {
                            "datastore".into()
                        } else if raw_k.contains("media") {
                            "media".into()
                        } else {
                            "docs".into()
                        };
                        (vid, vtitle, vdesc, vkind)
                    })
                    .collect()
            })
            .unwrap_or_default();

        // 解析本步使用的配置文件说明（slots.json["slots"]）
        let slot_doc_notes: Vec<(String, String)> = meta
            .and_then(|m| m["slot_ids"].as_array())
            .map(|ids| {
                let all_slots = self
                    .xray_json
                    .as_ref()
                    .and_then(|x| x["slots"].as_array())
                    .cloned()
                    .unwrap_or_default();
                ids.iter()
                    .filter_map(Value::as_str)
                    .filter_map(|sid| {
                        let found = all_slots.iter().find(|s| s["id"].as_str() == Some(sid))?;
                        let t = found["title"]
                            .as_str()
                            .map(|x| x.split('（').next().unwrap_or(x).trim().to_owned())
                            .unwrap_or_else(|| sid.to_owned());
                        let d = found["description"].as_str().unwrap_or("").to_owned();
                        Some((t, d))
                    })
                    .collect()
            })
            .unwrap_or_default();

        // 若没有显式 internal_flow，则智能从 summary / vibe_guidance / slot_doc_notes 拆出清晰的动作清单
        let action_points: Vec<(String, String)> = if !internal_flow.is_empty() {
            internal_flow
                .iter()
                .take(6)
                .map(|sub| {
                    let st = sub["label"]
                        .as_str()
                        .or_else(|| sub["title"].as_str())
                        .or_else(|| sub["id"].as_str())
                        .unwrap_or("执行子环节")
                        .to_owned();
                    let sd = sub["description"]
                        .as_str()
                        .or_else(|| sub["summary"].as_str())
                        .unwrap_or("")
                        .to_owned();
                    (st, sd)
                })
                .collect()
        } else {
            let mut pts = Vec::new();
            // 优先拆分带 ①②③④ 的细项
            let split_markers = ['①', '②', '③', '④', '⑤'];
            if split_markers.iter().any(|m| summary.contains(*m)) {
                let mut cur = String::new();
                for ch in summary.chars() {
                    if split_markers.contains(&ch) {
                        if !cur.trim().is_empty() {
                            let clean = cur.trim().trim_end_matches(['；', ';', '。', '：', ':']).to_owned();
                            if !clean.is_empty() && !clean.ends_with("拆解") {
                                pts.push((clean, String::new()));
                            }
                        }
                        cur.clear();
                    } else {
                        cur.push(ch);
                    }
                }
                let tail = cur.trim().trim_end_matches(['；', ';', '。']).to_owned();
                if !tail.is_empty() {
                    pts.push((tail, String::new()));
                }
            }
            if pts.is_empty() {
                pts.push(("核心任务".into(), summary.clone()));
            }
            for (st, sd) in &slot_doc_notes {
                pts.push((format!("参考规则 · {st}"), sd.clone()));
            }
            if let Some(ref vg) = vibe_guidance {
                pts.push(("质量底线".into(), vg.clone()));
            }
            pts
        };

        let prev = step_idx
            .checked_sub(1)
            .and_then(|i| self.metro_nodes.get(i))
            .map(|n| format!("第 {:02} 步「{}」的交接结果", step_idx, n.label))
            .unwrap_or_else(|| "整个流程的第一步（直接从外部或素材仓起步）".into());
        let next = self
            .metro_nodes
            .get(step_idx + 1)
            .map(|n| format!("交给第 {:02} 步「{}」继续处理", step_idx + 2, n.label))
            .unwrap_or_else(|| "这是最后一步，直接交付最终成品".into());

        // 查找这一步最近一次试跑的真实白话结论
        let latest_step_trial = self
            .selected_trial
            .as_ref()
            .filter(|t| t["step_id"].as_str() == Some(node.id.as_str()))
            .or_else(|| {
                self.recent_trials
                    .iter()
                    .find(|t| t["step_id"].as_str() == Some(node.id.as_str()))
            });
        let latest_human = latest_step_trial
            .map(|tr| extract_human_trial_result(tr, extract_trial_visuals(tr).0.len(), input_meta));

        let has_gate = self.pause_steps.contains(&node.id);
        let active_preset = self.current_preset_value();
        let is_bypassed = active_preset
            .and_then(|pr| pr["steps"][&node.id]["enabled"].as_bool())
            == Some(false);
        let is_stop_after = active_preset
            .and_then(|pr| pr["stop_after"].as_str())
            == Some(node.id.as_str());

        let (role_title, role_hint, role_col) = match node.freedom.as_str() {
            "locked" => (
                "稳定自动步骤",
                "这一步已经封装稳定，默认全自动跑完；如果你有新想法，依然可以随时让 AI 改做法。",
                p.ink_secondary,
            ),
            "vibe" => (
                "AI 深度创作步骤",
                "这一步由大模型按核心原则生成结果，非常适合你直接对 AI 提风格、角度和结构意见。",
                p.violet,
            ),
            _ => (
                "可按需调整步骤",
                "这一步有清晰的选项与规则仓，你可以直接点选切换方向，或直接让 AI 帮你微调。",
                p.accent,
            ),
        };

        let sid_gate = node.id.clone();
        let sid_byp = node.id.clone();
        let sid_stop = node.id.clone();
        let step_lbl_ai1 = node.label.clone();
        let step_lbl_ai2 = node.label.clone();
        let sid_ai1 = node.id.clone();
        let sid_ai2 = node.id.clone();

        // ① 拿到什么原料
        let mut stage1 = div()
            .relative()
            .flex_1()
            .min_w_0()
            .rounded(px(10.))
            .border_1()
            .border_color(c(p.border))
            .bg(c(p.surface))
            .pl(px(16.))
            .pr(px(14.))
            .py(px(14.))
            .v_flex()
            .gap(px(10.))
            .child(left_bar(12.0, 0.0, 3.5, p.info))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(c(p.info_soft))
                            .text_size(px(11.))
                            .font_bold()
                            .text_color(c(p.info))
                            .child("① 原料与依据"),
                    )
                    .child(div().text_size(px(12.5)).font_semibold().text_color(c(p.ink)).child("这一步开始前拿到什么")),
            )
            .child(
                div()
                    .v_flex()
                    .gap(px(3.))
                    .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child("上游来源"))
                    .child(div().text_size(px(12.5)).line_height(px(18.5)).text_color(c(p.ink)).child(prev)),
            );

        if !node.bound_input_keys.is_empty() {
            let mut cfg_box = div()
                .v_flex()
                .gap(px(5.))
                .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child("当前生效的设置"));
            for k in &node.bound_input_keys {
                let lbl = input_meta
                    .and_then(|m| m.get(k))
                    .and_then(|im| im["label"].as_str())
                    .map(|s| s.split('（').next().unwrap_or(s).trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| human_key_label(k));
                let raw = self.effective_inputs.get(k).and_then(Value::as_str).unwrap_or("");
                let nice = human_scalar_value(k, raw, input_meta);
                cfg_box = cfg_box.child(
                    div()
                        .px(px(9.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(c(p.recess))
                        .v_flex()
                        .gap(px(2.))
                        .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child(lbl))
                        .child(div().text_size(px(12.)).font_medium().text_color(c(p.ink)).child(nice)),
                );
            }
            stage1 = stage1.child(cfg_box);
        }

        if !step_vaults.is_empty() {
            let mut v_box = div()
                .v_flex()
                .gap(px(5.))
                .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child("关联的规则与资料仓（点击可打开）"));
            for (vi, (vid, vtitle, _, vkind)) in step_vaults.iter().enumerate() {
                let vid_c = vid.clone();
                let vt_c = vtitle.clone();
                let vk_c = vkind.clone();
                v_box = v_box.child(
                    div()
                        .id(SharedString::from(format!("insp-open-vault-{vi}")))
                        .cursor_pointer()
                        .px(px(9.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(c(p.slot_bg))
                        .border_1()
                        .border_color(c(p.border))
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_vault_modal(vid_c.clone(), vt_c.clone(), &vk_c, cx);
                        }))
                        .child(div().flex_1().min_w_0().text_size(px(12.)).font_medium().text_color(c(p.ink)).child(vtitle.clone()))
                        .child(lucide_icon("arrow-up-right", 12.5, p.accent)),
                );
            }
            stage1 = stage1.child(v_box);
        }

        // ② 内部具体做哪几件事
        let stage2 = div()
            .relative()
            .flex_1()
            .min_w_0()
            .rounded(px(10.))
            .border_1()
            .border_color(c(p.border))
            .bg(c(p.surface))
            .pl(px(16.))
            .pr(px(14.))
            .py(px(14.))
            .v_flex()
            .gap(px(9.))
            .child(left_bar(12.0, 0.0, 3.5, p.accent))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(c(p.accent_soft))
                            .text_size(px(11.))
                            .font_bold()
                            .text_color(c(p.accent))
                            .child("② 执行做法"),
                    )
                    .child(div().text_size(px(12.5)).font_semibold().text_color(c(p.ink)).child("内部具体做这几件事")),
            )
            .children(action_points.into_iter().enumerate().map(|(ai, (title, desc))| {
                div()
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(7.))
                    .bg(c(p.recess))
                    .v_flex()
                    .gap(px(3.))
                    .child(
                        div()
                            .h_flex()
                            .items_start()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(11.5))
                                    .font_bold()
                                    .text_color(c(p.accent))
                                    .child(format!("{}.", ai + 1)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.))
                                    .line_height(px(18.))
                                    .font_medium()
                                    .text_color(c(p.ink))
                                    .child(title),
                            ),
                    )
                    .when(!desc.is_empty(), |d| {
                        d.child(
                            div()
                                .pl(px(16.))
                                .text_size(px(11.5))
                                .line_height(px(17.5))
                                .text_color(c(p.ink_secondary))
                                .child(desc),
                        )
                    })
            }));

        // ③ 交出什么成品
        let stage3 = div()
            .relative()
            .flex_1()
            .min_w_0()
            .rounded(px(10.))
            .border_1()
            .border_color(c(p.border))
            .bg(c(p.surface))
            .pl(px(16.))
            .pr(px(14.))
            .py(px(14.))
            .v_flex()
            .gap(px(10.))
            .child(left_bar(12.0, 0.0, 3.5, p.violet))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(c(p.recess))
                            .text_size(px(11.))
                            .font_bold()
                            .text_color(c(p.violet))
                            .child("③ 交付成品"),
                    )
                    .child(div().text_size(px(12.5)).font_semibold().text_color(c(p.ink)).child("跑完后会产出什么")),
            )
            .child(
                div()
                    .v_flex()
                    .gap(px(3.))
                    .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child("下游去向"))
                    .child(div().text_size(px(12.5)).line_height(px(18.5)).text_color(c(p.ink)).child(next)),
            )
            .child(
                div()
                    .v_flex()
                    .gap(px(3.))
                    .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child("交接方式"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_medium()
                            .text_color(c(if has_gate { p.warn } else { p.ok }))
                            .child(if has_gate {
                                "跑完先停下来，等你看过结果点放行"
                            } else {
                                "跑完后自动流转到下一步"
                            }),
                    ),
            )
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(7.))
                    .bg(c(p.recess))
                    .v_flex()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_semibold()
                            .text_color(c(p.ink_muted))
                            .child("最近一次试跑结果"),
                    )
                    .when_some(latest_human, |d, hr| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(c(p.ink))
                                .child(hr.headline),
                        )
                        .when(!hr.items.is_empty(), |x| {
                            x.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(p.accent))
                                    .child(format!("已产出 {} 条可直接检阅的明细条目", hr.items.len())),
                            )
                        })
                    })
                    .when(latest_step_trial.is_none(), |d| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .text_color(c(p.ink_muted))
                                .child("这一步还没有试跑记录，可以现在试跑一次看看真实效果。"),
                        )
                        .child(
                            div()
                                .id("insp-run-now")
                                .mt(px(4.))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected_step_idx = step_idx;
                                    this.active_modal = AuthorModal::None;
                                    this.dock_tab = AuthorDockTab::Trial;
                                    this.prefs.author_logs_collapsed = false;
                                    this.run_step_trial(false, cx);
                                }))
                                .child(btn_outline(Some("play"), "现在试跑看看结果", p).h(px(26.)).text_size(px(11.5))),
                        )
                    }),
            );

        let body = div()
            .h(px(590.))
            .overflow_hidden()
            .child(
                div()
                    .size_full()
                    .p(px(20.))
                    .v_flex()
                    .gap(px(14.))
                    // 顶部角色定性卡
                    .child(
                        div()
                            .rounded(px(10.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border))
                            .px(px(16.))
                            .py(px(12.))
                            .v_flex()
                            .gap(px(6.))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .px(px(7.))
                                            .py(px(2.))
                                            .rounded(px(5.))
                                            .bg(c(p.accent_soft))
                                            .text_size(px(11.))
                                            .font_semibold()
                                            .text_color(c(role_col))
                                            .child(role_title),
                                    )
                                    .child(div().text_size(px(12.)).text_color(c(p.ink_muted)).child(role_hint)),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(20.))
                                    .text_color(c(p.ink))
                                    .child(summary),
                            ),
                    )
                    // 三阶段全景流（①原料 → ②做法 → ③成品）
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(px(12.))
                            .child(stage1)
                            .child(stage2)
                            .child(stage3),
                    )
                    // 执行模式切换（若卡带定义了多种模式）
                    .when(!modes.is_empty(), |d| {
                        let sid_m = node.id.clone();
                        d.child(
                            div()
                                .rounded(px(9.))
                                .border_1()
                                .border_color(c(p.border))
                                .bg(c(p.surface))
                                .px(px(14.))
                                .py(px(10.))
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(div().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child("切换这一步的做法模式"))
                                .child(div().h_flex().flex_wrap().gap(px(6.)).children(
                                    modes.into_iter().enumerate().map(|(mi, m)| {
                                        let mid = m["id"].as_str().or_else(|| m.as_str()).unwrap_or("").to_owned();
                                        let mlbl = m["label"].as_str().unwrap_or(&mid).to_owned();
                                        let act = mid == cur_mode;
                                        let sid_c = sid_m.clone();
                                        div()
                                            .id(SharedString::from(format!("insp-mode-{mi}")))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_step_mode_in_preset(sid_c.clone(), mid.clone(), cx);
                                            }))
                                            .child(if act {
                                                btn_mono(Some("check"), mlbl, p).h(px(26.)).px(px(10.)).text_size(px(11.5))
                                            } else {
                                                btn_outline(None, mlbl, p).h(px(26.)).px(px(10.)).text_size(px(11.5))
                                            })
                                    }),
                                )),
                        )
                    })
                    // 白话参与控制条（停顿验收 / 暂时跳过 / 到此交稿）
                    .child(
                        div()
                            .rounded(px(9.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .px(px(14.))
                            .py(px(11.))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .v_flex()
                                    .gap(px(2.))
                                    .child(div().text_size(px(12.5)).font_semibold().text_color(c(p.ink)).child("控制这一步的参与节奏"))
                                    .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child("只影响当前方案，随时可一键恢复")),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .id("insp-tog-gate")
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_step_pause_gate(sid_gate.clone(), cx);
                                            }))
                                            .child(if has_gate {
                                                btn_mono(Some("hand"), "已开启：跑完先等我验收", p).h(px(28.)).text_size(px(11.5))
                                            } else {
                                                btn_outline(Some("hand"), "跑完先停一下等我验收", p).h(px(28.)).text_size(px(11.5))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("insp-tog-bypass")
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_step_bypass_in_preset(sid_byp.clone(), cx);
                                            }))
                                            .child(if is_bypassed {
                                                btn_mono(Some("skip-forward"), "已跳过（点此恢复）", p).h(px(28.)).text_size(px(11.5))
                                            } else {
                                                btn_outline(Some("skip-forward"), "本套方案先跳过这步", p).h(px(28.)).text_size(px(11.5))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("insp-tog-stop")
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_step_stop_after_in_preset(sid_stop.clone(), cx);
                                            }))
                                            .child(if is_stop_after {
                                                btn_mono(Some("flag"), "已设为交稿终点", p).h(px(28.)).text_size(px(11.5))
                                            } else {
                                                btn_outline(Some("flag"), "跑到这步就先交稿", p).h(px(28.)).text_size(px(11.5))
                                            }),
                                    ),
                            ),
                    )
                    .overflow_y_scrollbar(),
            )
            .into_any_element();

        let footer = div()
            .w_full()
            .h_flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .id("insp-open-src")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_step_idx = step_idx;
                        this.open_selected_step_code(cx);
                    }))
                    .child(btn_outline(Some("code"), "查看底层源码", p).h(px(28.)).text_size(px(11.5))),
            )
            .child(
                div()
                    .h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("insp-ai-explain")
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let prompt = format!(
                                    "请用完全听得懂的大白话，给我详细讲讲第 {:02} 步「{step_lbl_ai1}」到底在干什么、为什么需要这一步、我平时可以怎么调它。",
                                    step_idx + 1
                                );
                                this.ask_ai_with_context(
                                    format!("白话讲解 · {step_lbl_ai1}"),
                                    json!({"kind": "step", "step_id": sid_ai1}),
                                    prompt,
                                    true,
                                    window,
                                    cx,
                                );
                            }))
                            .child(btn_outline(Some("sparkles"), "让 AI 用白话讲解这步", p).h(px(28.)).text_size(px(12.))),
                    )
                    .child(
                        div()
                            .id("insp-ai-edit")
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let prompt = format!(
                                    "我想调整第 {:02} 步「{step_lbl_ai2}」的做法，我希望它变成：",
                                    step_idx + 1
                                );
                                this.ask_ai_with_context(
                                    format!("改动 · {step_lbl_ai2}"),
                                    json!({"kind": "step", "step_id": sid_ai2}),
                                    prompt,
                                    false,
                                    window,
                                    cx,
                                );
                            }))
                            .child(btn_mono(Some("bot"), "让 AI 按我的想法改这步", p).h(px(28.)).text_size(px(12.))),
                    ),
            );

        self.modal_shell(
            960.0,
            format!("第 {:02} 步详解 · {}", step_idx + 1, node.label),
            Some("一眼看懂这步拿到什么、做了什么、交出什么，不需要懂代码".into()),
            body,
            Some(footer),
            cx,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_code_viewer_modal(
        &self,
        title: String,
        path: String,
        content: String,
        step_id: Option<String>,
        symbol: Option<String>,
        start_line: Option<usize>,
        end_line: Option<usize>,
        focus_entry_only: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let freedom = step_id
            .as_deref()
            .and_then(|sid| self.xray_json.as_ref().and_then(|x| x["steps"][sid]["freedom"].as_str()))
            .unwrap_or("locked")
            .to_owned();
        let audit = analyze_step_code_compliance(&path, &content, &freedom);
        let audit_ok = !audit.has_secret_risk && audit.boundary_ok;
        let has_entry = start_line.is_some();
        let display = if focus_entry_only && has_entry {
            extract_numbered_code_window(&content, start_line, end_line)
        } else {
            format_numbered_code(&content)
        };
        let lang = if path.ends_with(".py") {
            "python"
        } else if path.ends_with(".json") {
            "json"
        } else if path.ends_with(".rs") {
            "rust"
        } else if path.ends_with(".md") {
            "markdown"
        } else {
            "text"
        };
        let copy_src = content.clone();
        let path_ai = path.clone();
        let t_tog = title.clone();
        let p_tog = path.clone();
        let c_tog = content.clone();
        let sid_tog = step_id.clone();
        let sym_tog = symbol.clone();

        let body = div()
            .h(px(540.))
            .p(px(16.))
            .v_flex()
            .gap(px(10.))
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(if audit_ok { p.border } else { p.warn_border }))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(dot(if audit_ok { p.ok } else { p.warn }))
                            .child(div().text_size(px(12.)).font_medium().text_color(c(if audit_ok { p.ok } else { p.warn })).child(audit.compliance_label))
                            .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child(format!("{} 行 · {}", audit.total_lines, audit.side_effects.join(" / ")))),
                    )
                    .when(has_entry, |d| {
                        d.child(
                            div()
                                .id("code-toggle-focus")
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.active_modal = AuthorModal::CodeViewer {
                                        title: t_tog.clone(),
                                        path: p_tog.clone(),
                                        content: c_tog.clone(),
                                        step_id: sid_tog.clone(),
                                        symbol: sym_tog.clone(),
                                        start_line,
                                        end_line,
                                        focus_entry_only: !focus_entry_only,
                                    };
                                    cx.notify();
                                }))
                                .child(btn_outline(
                                    None,
                                    if focus_entry_only { "展开完整文件" } else { "仅看本步入口" },
                                    p,
                                ).h(px(24.)).text_size(px(11.))),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c(p.border))
                    .bg(c(p.recess))
                    .child(
                        div()
                            .size_full()
                            .p(px(12.))
                            .child(selectable_code_block("author-code-view", lang, &display))
                            .overflow_y_scrollbar(),
                    ),
            )
            .into_any_element();

        let footer = div()
            .w_full()
            .h_flex()
            .items_center()
            .justify_between()
            .child(div().truncate().font_family(MONO_FONT).text_size(px(11.5)).text_color(c(p.ink_muted)).child(path))
            .child(
                div()
                    .h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("code-ask-ai")
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.active_modal = AuthorModal::None;
                                this.pick_target_for_ai(
                                    format!("源码 · {path_ai}"),
                                    json!({"kind": "code_file", "file": path_ai}),
                                    cx,
                                );
                            }))
                            .child(btn_outline(Some("bot"), "让 AI 审查 / 修改", p).h(px(28.))),
                    )
                    .child(
                        div()
                            .id("code-copy-btn")
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_text(copy_src.clone(), "源码", cx);
                            }))
                            .child(btn_outline(Some("copy"), "复制源码", p).h(px(28.))),
                    )
                    .child(
                        div()
                            .id("code-close-btn")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = AuthorModal::None;
                                cx.notify();
                            }))
                            .child(btn_outline(None, "关闭", p).h(px(28.))),
                    ),
            );

        self.modal_shell(920.0, title, symbol.map(|s| format!("入口函数 · {s}()")), body, Some(footer), cx)
    }

    /// 零原始 JSON 的人类可读文档仓（自动把所有 .json 规则/词库/收件箱渲染为清晰的中文卡片与芯片）。
    fn render_vault_docs_modal(
        &self,
        vault_id: String,
        title: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let all_slots = self
            .xray_json
            .as_ref()
            .and_then(|x| x["slots"].as_array())
            .cloned()
            .unwrap_or_default();

        // 根据 slots.json 为每个仓内文件映射友好的中文名称与说明
        let human_file_meta = |rel: &str, fallback_title: &str| -> (String, String) {
            let fname = rel.rsplit(['/', '\\']).next().unwrap_or(rel);
            if let Some(found) = all_slots.iter().find(|s| {
                s["file"]
                    .as_str()
                    .is_some_and(|fp| fp.ends_with(fname) || fp == rel)
            }) {
                let t = found["title"]
                    .as_str()
                    .map(|x| x.split('（').next().unwrap_or(x).trim().to_owned())
                    .filter(|x| !x.is_empty())
                    .unwrap_or_else(|| fallback_title.to_owned());
                let d = found["description"].as_str().unwrap_or("").to_owned();
                return (t, d);
            }
            let nice_name = match fname {
                "vip_inbox.json" => "指定作品拆解收件箱",
                "viral_sources.json" => "高流量作品猎场词库",
                "redline_rules.json" => "红线拦截与淘汰规则",
                "ranking_ladder.json" => "作品价值打分与排榜规则",
                _ => {
                    if !fallback_title.is_empty() && fallback_title != rel {
                        fallback_title
                    } else {
                        fname
                    }
                }
            };
            (nice_name.to_owned(), String::new())
        };

        let copy_body = self
            .docs_vault_content
            .as_ref()
            .map(|(_, c)| c.clone())
            .unwrap_or_default();
        let rel_for_ai = self
            .docs_vault_content
            .as_ref()
            .map(|(r, _)| r.clone())
            .unwrap_or_default();
        let active_human_title = self
            .docs_vault_content
            .as_ref()
            .map(|(r, _)| human_file_meta(r, r).0)
            .unwrap_or_else(|| title.clone());
        let vid_ai = vault_id.clone();

        let body = div()
            .h(px(540.))
            .overflow_hidden()
            .flex()
            .flex_row()
            .items_stretch()
            .child(
                div()
                    .w(px(276.))
                    .flex_shrink_0()
                    .h_full()
                    .overflow_hidden()
                    .border_r_1()
                    .border_color(c(p.border))
                    .bg(c(p.rail))
                    .p(px(12.))
                    .v_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .px(px(4.))
                            .text_size(px(11.5))
                            .font_semibold()
                            .text_color(c(p.ink_muted))
                            .child(format!("仓内档案（共 {} 份）", self.docs_vault_files.len())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .child(
                                div()
                                    .size_full()
                                    .v_flex()
                                    .gap(px(5.))
                                    .when(self.docs_vault_files.is_empty(), |d| {
                                        d.child(div().py(px(16.)).text_size(px(12.)).text_color(c(p.ink_muted)).child("仓内暂无档案"))
                                    })
                                    .children(self.docs_vault_files.iter().enumerate().map(|(fi, f)| {
                                        let rel = f["rel_path"].as_str().or_else(|| f["path"].as_str()).unwrap_or("").to_owned();
                                        let raw_t = f["title"].as_str().unwrap_or("");
                                        let (ftitle, fdesc) = human_file_meta(&rel, raw_t);
                                        let act = self.docs_vault_content.as_ref().is_some_and(|(r, _)| r == &rel);
                                        let vid_c = vault_id.clone();
                                        let rel_c = rel.clone();
                                        div()
                                            .id(SharedString::from(format!("vdoc-{fi}")))
                                            .relative()
                                            .cursor_pointer()
                                            .pl(px(14.))
                                            .pr(px(10.))
                                            .py(px(9.))
                                            .rounded(px(8.))
                                            .bg(c(if act { p.surface } else { p.rail }))
                                            .border_1()
                                            .border_color(c(if act { p.accent_border } else { p.rail }))
                                            .v_flex()
                                            .gap(px(3.))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.read_docs_vault_file(vid_c.clone(), rel_c.clone(), cx);
                                            }))
                                            .when(act, |d| d.child(left_bar(8.0, 0.0, 3.0, p.accent)))
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .font_semibold()
                                                    .text_color(c(if act { p.ink } else { p.ink_secondary }))
                                                    .child(ftitle),
                                            )
                                            .when(!fdesc.is_empty(), |d| {
                                                d.child(
                                                    div()
                                                        .text_size(px(11.))
                                                        .line_height(px(15.5))
                                                        .text_color(c(p.ink_muted))
                                                        .child(fdesc),
                                                )
                                            })
                                    }))
                                    .overflow_y_scrollbar(),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(c(p.page))
                    .overflow_hidden()
                    .child(
                        div()
                            .size_full()
                            .p(px(18.))
                            .child(if let Some((rel, content)) = self.docs_vault_content.as_ref() {
                                let (ftitle, fdesc) = human_file_meta(rel, rel);
                                let is_json = rel.to_ascii_lowercase().ends_with(".json");
                                let mut reader = div().v_flex().gap(px(12.)).child(
                                    div()
                                        .v_flex()
                                        .gap(px(3.))
                                        .child(div().text_size(px(15.)).font_bold().text_color(c(p.ink)).child(ftitle))
                                        .when(!fdesc.is_empty(), |d| {
                                            d.child(div().text_size(px(12.)).text_color(c(p.ink_secondary)).child(fdesc))
                                        }),
                                );
                                if is_json {
                                    if let Ok(parsed) = serde_json::from_str::<Value>(content) {
                                        reader = reader.child(render_human_json_cards(
                                            "vdoc-human",
                                            &parsed,
                                            p,
                                            None,
                                        ));
                                    } else {
                                        reader = reader.child(selectable_markdown("vdoc-fb", content.clone()));
                                    }
                                } else {
                                    reader = reader.child(selectable_markdown("vdoc-md", content.clone()));
                                }
                                reader
                            } else {
                                div()
                                    .py(px(36.))
                                    .text_center()
                                    .text_size(px(12.5))
                                    .text_color(c(p.ink_muted))
                                    .child("点击左侧任意档案即可阅读清晰中文内容。")
                            })
                            .overflow_y_scrollbar(),
                    ),
            )
            .into_any_element();

        let footer = div()
            .w_full()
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
                            .text_size(px(11.5))
                            .text_color(c(p.ink_muted))
                            .child("这里的内容无需手改代码，直接对 AI 说想加什么词、加什么链接或改哪条规则"),
                    )
                    .when(!copy_body.is_empty(), |d| {
                        d.child(
                            div()
                                .id("vdoc-copy-btn")
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_text(copy_body.clone(), "档案内容", cx);
                                }))
                                .child(btn_outline(Some("copy"), "复制", p).h(px(26.)).px(px(8.)).text_size(px(11.5))),
                        )
                    }),
            )
            .child(
                div()
                    .h_flex()
                    .gap(px(6.))
                    .when(!rel_for_ai.is_empty(), |d| {
                        let ht_ai = active_human_title.clone();
                        d.child(
                            div()
                                .id("vdoc-ask-ai")
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let prefill = format!("请帮我修改「{ht_ai}」这份档案，我想：");
                                    this.ask_ai_with_context(
                                        format!("档案 · {ht_ai}"),
                                        json!({
                                            "kind": "docs_vault_file",
                                            "vault_id": vid_ai,
                                            "rel_path": rel_for_ai
                                        }),
                                        prefill,
                                        false,
                                        window,
                                        cx,
                                    );
                                }))
                                .child(btn_mono(Some("bot"), "让 AI 帮我修改这份档案", p).h(px(30.)).text_size(px(12.))),
                        )
                    }),
            );

        self.modal_shell(
            960.0,
            title,
            Some("规则与词库档案 · 人类可读视图（如需调整直接吩咐 AI）".into()),
            body,
            Some(footer),
            cx,
        )
    }

    /// 作品资料库（SQLite）主从双栏人类阅读器 + 人类可读「采集信源概览」（彻底移除原始 JSON 代码编辑器！）。
    fn render_vault_datastore_modal(
        &mut self,
        vault_id: String,
        title: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let vid_q = vault_id.clone();
        let vid_f = vault_id.clone();
        let vid_ai = vault_id.clone();
        let title_ai = title.clone();

        let extract_row_title = |row: &Value| -> String {
            row["zh_title"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| row["seed_title"].as_str().filter(|s| !s.trim().is_empty()))
                .or_else(|| row["title"].as_str().filter(|s| !s.trim().is_empty()))
                .or_else(|| row["raw_title"].as_str().filter(|s| !s.trim().is_empty()))
                .or_else(|| row["headline"].as_str().filter(|s| !s.trim().is_empty()))
                .or_else(|| row["name"].as_str().filter(|s| !s.trim().is_empty()))
                .or_else(|| row["kernel_id"].as_str().filter(|s| !s.trim().is_empty()))
                .unwrap_or("作品母版记录")
                .to_owned()
        };
        let extract_row_sub = |row: &Value| -> String {
            row["opening_hook"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| row["hook_formula"].as_str().filter(|s| !s.trim().is_empty()))
                .or_else(|| row["summary"].as_str().filter(|s| !s.trim().is_empty()))
                .or_else(|| row["key_takeaway"].as_str().filter(|s| !s.trim().is_empty()))
                .or_else(|| row["track_name"].as_str().filter(|s| !s.trim().is_empty()))
                .or_else(|| row["source_name"].as_str().filter(|s| !s.trim().is_empty()))
                .unwrap_or("")
                .to_owned()
        };

        let sel_idx = if self.datastore_rows.is_empty() {
            0
        } else {
            self.selected_datastore_row.min(self.datastore_rows.len() - 1)
        };
        let selected_row = self.datastore_rows.get(sel_idx).cloned();

        let top_bar = div()
            .flex_shrink_0()
            .px(px(16.))
            .py(px(10.))
            .border_b_1()
            .border_color(c(p.border))
            .bg(c(p.rail))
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
                            .id("ds-refresh-btn")
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.query_datastore_rows(vid_q.clone(), cx);
                            }))
                            .child(btn_outline(Some("refresh-cw"), "刷新列表", p).h(px(28.)).text_size(px(12.))),
                    )
                    .child(
                        div()
                            .id("ds-fetch-btn")
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.fetch_datastore_now(vid_f.clone(), cx);
                            }))
                            .child(btn_outline(Some("zap"), "立即采集新素材", p).h(px(28.)).text_size(px(12.))),
                    )
                    .child(
                        div()
                            .id("ds-src-tab")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.ds_sources_tab = !this.ds_sources_tab;
                                cx.notify();
                            }))
                            .child(btn_outline(
                                Some("book-open"),
                                if self.ds_sources_tab { "返回作品资料库" } else { "查看采集信源" },
                                p,
                            ).h(px(28.)).text_size(px(12.))),
                    ),
            )
            .child(
                div()
                    .id("ds-ask-ai-global")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let prefill = format!("关于资料库「{title_ai}」，请帮我整理或筛选：");
                        this.ask_ai_with_context(
                            format!("资料库 · {title_ai}"),
                            json!({"kind": "datastore", "vault_id": vid_ai}),
                            prefill,
                            false,
                            window,
                            cx,
                        );
                    }))
                    .child(btn_mono(Some("bot"), "让 AI 帮我筛选 / 增删信源", p).h(px(28.)).text_size(px(12.))),
            );

        let main_content: AnyElement = if self.ds_sources_tab {
            let parsed_src: Option<Value> = serde_json::from_str(&self.ds_sources_cache).ok();
            div()
                .flex_1()
                .min_h_0()
                .bg(c(p.page))
                .overflow_hidden()
                .child(
                    div()
                        .size_full()
                        .p(px(18.))
                        .child(if let Some(ref val) = parsed_src {
                            render_human_json_cards(
                                "ds-src-human",
                                val,
                                p,
                                Some("当前还没有配置外部采集信源，对右侧 AI 助手说出你想监控的平台或词库即可自动配置。"),
                            )
                        } else {
                            div()
                                .py(px(36.))
                                .text_center()
                                .text_size(px(12.5))
                                .text_color(c(p.ink_muted))
                                .child("当前资料库未单独配置采集信源，由上游步骤的猎场规则统一供料。")
                        })
                        .overflow_y_scrollbar(),
                )
                .into_any_element()
        } else {
            let left_list = div()
                .w(px(360.))
                .flex_shrink_0()
                .h_full()
                .border_r_1()
                .border_color(c(p.border))
                .bg(c(p.rail))
                .overflow_hidden()
                .child(
                    div()
                        .size_full()
                        .p(px(10.))
                        .v_flex()
                        .gap(px(6.))
                        .when(self.datastore_rows.is_empty(), |x| {
                            x.child(
                                div()
                                    .py(px(36.))
                                    .px(px(14.))
                                    .text_center()
                                    .text_size(px(12.5))
                                    .text_color(c(p.ink_muted))
                                    .child("当前资料库暂无记录，点击上方「立即采集新素材」开始积累。"),
                            )
                        })
                        .children(self.datastore_rows.iter().take(60).enumerate().map(|(ri, row)| {
                            let ttl = extract_row_title(row);
                            let sub: String = extract_row_sub(row).chars().take(72).collect();
                            let flag = row["editorial_flag"].as_str().unwrap_or("normal").to_owned();
                            let act = ri == sel_idx;
                            div()
                                .id(SharedString::from(format!("ds-row-sel-{ri}")))
                                .relative()
                                .cursor_pointer()
                                .pl(px(14.))
                                .pr(px(10.))
                                .py(px(9.))
                                .rounded(px(8.))
                                .bg(c(if act { p.surface } else { p.rail }))
                                .border_1()
                                .border_color(c(if act { p.accent } else if flag == "pinned" { p.ok_border } else { p.border }))
                                .v_flex()
                                .gap(px(4.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected_datastore_row = ri;
                                    cx.notify();
                                }))
                                .when(act, |d| d.child(left_bar(8.0, 0.0, 3.0, p.accent)))
                                .child(
                                    div()
                                        .h_flex()
                                        .items_start()
                                        .justify_between()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(px(12.5))
                                                .line_height(px(17.5))
                                                .font_semibold()
                                                .text_color(c(p.ink))
                                                .child(ttl),
                                        )
                                        .when(flag != "normal", |x| {
                                            x.child(
                                                div()
                                                    .flex_shrink_0()
                                                    .px(px(6.))
                                                    .py(px(1.))
                                                    .rounded(px(4.))
                                                    .bg(c(if flag == "pinned" { p.ok_soft } else { p.recess }))
                                                    .text_size(px(10.5))
                                                    .font_medium()
                                                    .text_color(c(if flag == "pinned" { p.ok } else { p.ink_muted }))
                                                    .child(if flag == "pinned" { "必讲" } else { "已忽略" }),
                                            )
                                        }),
                                )
                                .when(!sub.is_empty(), |x| {
                                    x.child(
                                        div()
                                            .text_size(px(11.5))
                                            .line_height(px(16.))
                                            .text_color(c(p.ink_muted))
                                            .child(sub),
                                    )
                                })
                        }))
                        .overflow_y_scrollbar(),
                );

            let right_detail = div()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(c(p.page))
                .overflow_hidden()
                .child(if let Some(row) = selected_row {
                    let ttl = extract_row_title(&row);
                    let id_val = row["id"].clone();
                    let cluster_id = row["cluster_id"].as_str().unwrap_or("").to_owned();
                    let flag = row["editorial_flag"].as_str().unwrap_or("normal").to_owned();
                    let origin_url = row["origin_url"]
                        .as_str()
                        .or_else(|| row["url"].as_str())
                        .or_else(|| row["canon_url"].as_str())
                        .unwrap_or("")
                        .to_owned();

                    // 提取所有人类有价值的详细拆解字段（绝不展示哈希/raw JSON）
                    let mut sections: Vec<(String, String)> = Vec::new();
                    let priority_fields = [
                        "opening_hook",
                        "hook_formula",
                        "core_mechanism",
                        "twist_payoff",
                        "recommended_pipeline",
                        "slot_chain",
                        "top_comment_insight",
                        "ready_input_prompt",
                        "summary",
                        "key_takeaway",
                        "snippet",
                        "track_name",
                        "source_name",
                    ];
                    for fk in priority_fields {
                        if let Some(s) = row.get(fk).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                            sections.push((human_key_label(fk), s.to_owned()));
                        }
                    }

                    let mut metric_chips: Vec<String> = Vec::new();
                    if let Some(v) = row["views"].as_u64().filter(|&x| x > 0) {
                        metric_chips.push(format!("播放 {}", format_cn_count(v)));
                    }
                    if let Some(v) = row["likes"].as_u64().filter(|&x| x > 0) {
                        metric_chips.push(format!("点赞 {}", format_cn_count(v)));
                    }
                    if let Some(v) = row["kernel_score"].as_f64().or_else(|| row["score"].as_f64()) {
                        metric_chips.push(format!("复刻价值 {v:.1} 分"));
                    }

                    let vid_p = vault_id.clone();
                    let vid_n = vault_id.clone();
                    let vid_i = vault_id.clone();
                    let id_p = id_val.clone();
                    let cid_p = cluster_id.clone();
                    let id_n = id_val.clone();
                    let cid_n = cluster_id.clone();
                    let id_i = id_val;
                    let cid_i = cluster_id;
                    let ttl_ai = ttl.clone();
                    let url_open = origin_url.clone();
                    let url_ai = origin_url;
                    let vid_item_ai = vault_id.clone();

                    div()
                        .size_full()
                        .v_flex()
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .size_full()
                                        .p(px(18.))
                                        .v_flex()
                                        .gap(px(12.))
                                        .child(
                                            div()
                                                .v_flex()
                                                .gap(px(6.))
                                                .child(
                                                    div()
                                                        .text_size(px(15.5))
                                                        .line_height(px(22.))
                                                        .font_bold()
                                                        .text_color(c(p.ink))
                                                        .child(ttl),
                                                )
                                                .when(!metric_chips.is_empty() || !url_open.is_empty(), |d| {
                                                    d.child(
                                                        div()
                                                            .flex()
                                                            .flex_wrap()
                                                            .items_center()
                                                            .gap(px(6.))
                                                            .children(metric_chips.into_iter().map(|m| {
                                                                div()
                                                                    .px(px(8.))
                                                                    .py(px(2.5))
                                                                    .rounded(px(5.))
                                                                    .bg(c(p.surface))
                                                                    .border_1()
                                                                    .border_color(c(p.border))
                                                                    .text_size(px(11.5))
                                                                    .font_medium()
                                                                    .text_color(c(p.ink_secondary))
                                                                    .child(m)
                                                            }))
                                                            .when(!url_open.is_empty(), |x| {
                                                                x.child(
                                                                    div()
                                                                        .id("ds-det-open-url")
                                                                        .cursor_pointer()
                                                                        .on_click(move |_, _, _| open_file_in_os(&url_open))
                                                                        .child(btn_outline(Some("arrow-up-right"), "打开原作品", p).h(px(24.)).px(px(8.)).text_size(px(11.))),
                                                                )
                                                            }),
                                                    )
                                                }),
                                        )
                                        .when(sections.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .p(px(14.))
                                                    .rounded(px(9.))
                                                    .bg(c(p.surface))
                                                    .border_1()
                                                    .border_color(c(p.border))
                                                    .text_size(px(12.5))
                                                    .text_color(c(p.ink_muted))
                                                    .child("这条记录目前只含基础标题与状态信息。"),
                                            )
                                        })
                                        .children(sections.into_iter().map(|(sec_lbl, sec_val)| {
                                            div()
                                                .rounded(px(9.))
                                                .bg(c(p.surface))
                                                .border_1()
                                                .border_color(c(p.border))
                                                .px(px(14.))
                                                .py(px(11.))
                                                .v_flex()
                                                .gap(px(5.))
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .font_semibold()
                                                        .text_color(c(p.accent))
                                                        .child(sec_lbl),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(12.5))
                                                        .line_height(px(20.))
                                                        .text_color(c(p.ink))
                                                        .child(sec_val),
                                                )
                                        }))
                                        .overflow_y_scrollbar(),
                                ),
                        )
                        // 详情底部操作条
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(18.))
                                .py(px(10.))
                                .border_t_1()
                                .border_color(c(p.border))
                                .bg(c(p.rail))
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .h_flex()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .id("ds-det-pin")
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.mutate_datastore_flag(vid_p.clone(), id_p.clone(), cid_p.clone(), "pinned", cx);
                                                }))
                                                .child(if flag == "pinned" {
                                                    btn_mono(Some("check"), "已标必讲", p).h(px(28.)).text_size(px(11.5))
                                                } else {
                                                    btn_outline(None, "标为必讲", p).h(px(28.)).text_size(px(11.5))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id("ds-det-nrm")
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.mutate_datastore_flag(vid_n.clone(), id_n.clone(), cid_n.clone(), "normal", cx);
                                                }))
                                                .child(btn_outline(None, "恢复正常", p).h(px(28.)).text_size(px(11.5))),
                                        )
                                        .child(
                                            div()
                                                .id("ds-det-ign")
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.mutate_datastore_flag(vid_i.clone(), id_i.clone(), cid_i.clone(), "ignored", cx);
                                                }))
                                                .child(btn_outline(None, "忽略这条", p).h(px(28.)).text_size(px(11.5))),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("ds-det-ask-ai")
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            let prefill = format!("请基于资料库里这条母版《{ttl_ai}》，帮我仿写或调整：");
                                            this.ask_ai_with_context(
                                                format!("母版 · {ttl_ai}"),
                                                json!({
                                                    "kind": "datastore_row",
                                                    "vault_id": vid_item_ai,
                                                    "title": ttl_ai,
                                                    "url": url_ai
                                                }),
                                                prefill,
                                                false,
                                                window,
                                                cx,
                                            );
                                        }))
                                        .child(btn_mono(Some("bot"), "让 AI 基于这条母版创作/优化", p).h(px(28.)).text_size(px(11.5))),
                                ),
                        )
                } else {
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(c(p.ink_muted))
                        .child("点击左侧任意作品记录，在此查看完整拆解详情")
                });

            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .flex()
                .flex_row()
                .items_stretch()
                .child(left_list)
                .child(right_detail)
                .into_any_element()
        };

        let body = div()
            .h(px(560.))
            .overflow_hidden()
            .v_flex()
            .child(top_bar)
            .child(main_content)
            .into_any_element();

        self.modal_shell(
            1040.0,
            title,
            Some(format!("作品资料库 · 共沉淀 {} 条记录（点左侧条目直读完整拆解）", self.datastore_rows.len())),
            body,
            None,
            cx,
        )
    }

    fn render_vault_media_modal(
        &self,
        vault_id: String,
        title: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let vid_up = vault_id.clone();
        let filtered: Vec<Value> = self
            .media_vault_items
            .iter()
            .filter(|m| {
                if self.media_locked_only && m["locked_for_reuse"].as_bool() != Some(true) {
                    return false;
                }
                if self.media_cat_filter != "all"
                    && m["category"].as_str().unwrap_or("") != self.media_cat_filter.as_str()
                {
                    return false;
                }
                true
            })
            .cloned()
            .collect();

        let body = div()
            .h(px(520.))
            .p(px(16.))
            .v_flex()
            .gap(px(12.))
            .child(
                div()
                    .flex_shrink_0()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div().h_flex().gap(px(4.)).children(
                            [("all", "全部"), ("character", "角色"), ("scene", "场景"), ("prop", "道具")].into_iter().map(|(cat, lbl)| {
                                let act = self.media_cat_filter == cat;
                                div()
                                    .id(SharedString::from(format!("mv-cat-{cat}")))
                                    .cursor_pointer()
                                    .h(px(26.))
                                    .px(px(10.))
                                    .rounded(px(6.))
                                    .bg(c(if act { p.surface_soft } else { p.rail }))
                                    .border_1()
                                    .border_color(c(if act { p.border_strong } else { p.border }))
                                    .h_flex()
                                    .items_center()
                                    .text_size(px(11.5))
                                    .text_color(c(if act { p.ink } else { p.ink_muted }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.media_cat_filter = cat.into();
                                        cx.notify();
                                    }))
                                    .child(lbl)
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
                                    .id("mv-lock-only")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.media_locked_only = !this.media_locked_only;
                                        cx.notify();
                                    }))
                                    .child(btn_outline(
                                        Some("lock"),
                                        if self.media_locked_only { "仅看已锁定 ✓" } else { "仅看已锁定" },
                                        p,
                                    ).h(px(28.)).text_size(px(11.5))),
                            )
                            .child(
                                div()
                                    .id("mv-upload-btn")
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.upload_media_vault_from_disk(vid_up.clone(), cx);
                                    }))
                                    .child(btn_mono(Some("upload"), "上传本地素材", p).h(px(28.)).text_size(px(12.))),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .size_full()
                            .when(filtered.is_empty(), |d| {
                                d.child(div().py(px(32.)).text_center().text_size(px(12.)).text_color(c(p.ink_muted)).child("共享媒体仓暂无匹配素材，点击右上角「上传本地素材」入库复用。"))
                            })
                            .when(!filtered.is_empty(), |d| {
                                d.child(
                                    div().flex().flex_wrap().gap(px(10.)).children(
                                        filtered.into_iter().take(40).enumerate().map(|(mi, item)| {
                                            let aid = item["id"].as_str().unwrap_or("").to_owned();
                                            let label = item["name"].as_str().or_else(|| item["label"].as_str()).unwrap_or(&aid).to_owned();
                                            let cat = item["category"].as_str().unwrap_or("asset").to_owned();
                                            let abs_p = item["abs_path"].as_str().unwrap_or("").to_owned();
                                            let locked = item["locked_for_reuse"].as_bool().unwrap_or(false);
                                            let is_img = item["media_kind"].as_str() == Some("image")
                                                && std::path::Path::new(&abs_p).is_file();
                                            let vid_l = vault_id.clone();
                                            let vid_d = vault_id.clone();
                                            let aid_l = aid.clone();
                                            let aid_d = aid.clone();
                                            let abs_open = abs_p.clone();
                                            div()
                                                .w(px(244.))
                                                .rounded(px(9.))
                                                .bg(c(p.surface))
                                                .border_1()
                                                .border_color(c(if locked { p.ok_border } else { p.border }))
                                                .overflow_hidden()
                                                .v_flex()
                                                .when(is_img, |x| {
                                                    x.child(
                                                        div()
                                                            .w_full()
                                                            .h(px(120.))
                                                            .bg(c(p.gallery_frame))
                                                            .child(
                                                                img(PathBuf::from(&abs_p))
                                                                    .w_full()
                                                                    .h_full()
                                                                    .object_fit(ObjectFit::Cover),
                                                            ),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .p(px(10.))
                                                        .v_flex()
                                                        .gap(px(6.))
                                                        .child(
                                                            div()
                                                                .h_flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .gap(px(6.))
                                                                .child(div().truncate().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child(label))
                                                                .child(div().flex_shrink_0().text_size(px(10.5)).text_color(c(p.ink_muted)).child(cat)),
                                                        )
                                                        .child(
                                                            div()
                                                                .h_flex()
                                                                .gap(px(5.))
                                                                .child(
                                                                    div()
                                                                        .id(SharedString::from(format!("mv-lock-{mi}")))
                                                                        .cursor_pointer()
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            this.mutate_media_vault_asset(vid_l.clone(), aid_l.clone(), "toggle_lock", cx);
                                                                        }))
                                                                        .child(btn_outline(Some("lock"), if locked { "已锁复用" } else { "锁定" }, p).h(px(24.)).px(px(7.)).text_size(px(11.))),
                                                                )
                                                                .when(!abs_open.is_empty(), |x| {
                                                                    x.child(
                                                                        div()
                                                                            .id(SharedString::from(format!("mv-rev-{mi}")))
                                                                            .cursor_pointer()
                                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                                this.open_local_file_via_backend(abs_open.clone(), true, cx);
                                                                            }))
                                                                            .child(btn_outline(None, "定位", p).h(px(24.)).px(px(7.)).text_size(px(11.))),
                                                                    )
                                                                })
                                                                .child(
                                                                    div()
                                                                        .id(SharedString::from(format!("mv-del-{mi}")))
                                                                        .cursor_pointer()
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            this.mutate_media_vault_asset(vid_d.clone(), aid_d.clone(), "delete", cx);
                                                                        }))
                                                                        .child(btn_outline(None, "删除", p).h(px(24.)).px(px(7.)).text_size(px(11.))),
                                                                ),
                                                        ),
                                                )
                                        }),
                                    ),
                                )
                            })
                            .overflow_y_scrollbar(),
                    ),
            )
            .into_any_element();

        self.modal_shell(840.0, title, Some(format!("共享媒体资产仓 · {vault_id} · {} 项", self.media_vault_items.len())), body, None, cx)
    }

    fn render_audit_modal(
        &self,
        loading: bool,
        report: Option<CardEnterpriseAuditReport>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let body = div()
            .h(px(480.))
            .p(px(18.))
            .v_flex()
            .gap(px(12.))
            .when(loading, |d| {
                d.child(div().py(px(40.)).text_center().text_color(c(p.ink_muted)).child("正在执行整链企业规范静态体检…"))
            })
            .when_some(report, |d, rep| {
                let md = format_card_audit_markdown(&rep);
                d.child(
                    div()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(c(p.border))
                        .bg(c(p.surface))
                        .px(px(14.))
                        .py(px(10.))
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_size(px(13.)).font_semibold().text_color(c(p.ink)).child(rep.overall_grade))
                        .child(
                            div()
                                .id("audit-copy-md")
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_text(md.clone(), "体检报告", cx);
                                }))
                                .child(btn_outline(Some("copy"), "复制报告", p).h(px(26.)).text_size(px(11.5))),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .v_flex()
                        .gap(px(6.))
                        .children(rep.rows.into_iter().map(|r| {
                            let ok = r.audit.as_ref().is_some_and(|a| !a.has_secret_risk && a.boundary_ok);
                            div()
                                .px(px(12.))
                                .py(px(9.))
                                .rounded(px(8.))
                                .bg(c(p.surface))
                                .border_1()
                                .border_color(c(p.border))
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .h_flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(lucide_icon(if ok { "check" } else { "triangle-alert" }, 13.0, if ok { p.ok } else { p.warn }))
                                        .child(div().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child(format!("{:02} {}", r.step_idx + 1, r.label)))
                                        .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child(r.code_path)),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(c(if ok { p.ok } else { p.warn }))
                                        .child(r.audit.map(|a| a.compliance_label).unwrap_or_else(|| "待查".into())),
                                )
                        }))
                        .overflow_y_scrollbar(),
                )
            })
            .into_any_element();

        self.modal_shell(780.0, "整链体检", Some("拓扑、密钥红线与房间边界静态审查".into()), body, None, cx)
    }

    fn render_runtime_mirror_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let body = div()
            .h(px(420.))
            .p(px(18.))
            .v_flex()
            .gap(px(12.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(12.5)).text_color(c(p.ink_muted)).child(format!("运行台已登记 {} 个实例房间", self.runtime_mirror_instances.len())))
                    .child(
                        div()
                            .id("rm-create-btn")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.create_runtime_mirror_instance(cx);
                            }))
                            .child(btn_mono(Some("plus"), "按当前卡带新建测试房间", p).h(px(28.)).text_size(px(12.))),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .v_flex()
                    .gap(px(6.))
                    .children(self.runtime_mirror_instances.iter().enumerate().map(|(ii, inst)| {
                        let iid = inst["id"].as_str().unwrap_or("").to_owned();
                        let name = inst["name"].as_str().unwrap_or(&iid).to_owned();
                        let paused = inst["status"].as_str() == Some("paused");
                        let iid_t = iid.clone();
                        let iid_w = iid.clone();
                        div()
                            .px(px(12.))
                            .py(px(10.))
                            .rounded(px(8.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(dot(if paused { p.ink_muted } else { p.ok }))
                                    .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child(name)),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("rm-tog-{ii}")))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_runtime_mirror_instance(iid_t.clone(), paused, cx);
                                            }))
                                            .child(btn_outline(None, if paused { "恢复" } else { "暂停" }, p).h(px(26.)).text_size(px(11.5))),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("rm-wake-{ii}")))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.wake_runtime_mirror_instance(iid_w.clone(), cx);
                                            }))
                                            .child(btn_outline(Some("play"), "立即运行", p).h(px(26.)).text_size(px(11.5))),
                                    ),
                            )
                    }))
                    .overflow_y_scrollbar(),
            )
            .into_any_element();

        self.modal_shell(700.0, "运行态镜像", Some("查看与遥控本机运行台产线房间".into()), body, None, cx)
    }

    fn render_author_settings_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let tab_bar = div()
            .px(px(18.))
            .pt(px(12.))
            .h_flex()
            .gap(px(6.))
            .children(
                [
                    (AuthorSettingsTab::Theme, "外观主题"),
                    (AuthorSettingsTab::Drivers, "AI 驱动"),
                    (AuthorSettingsTab::McpHub, "宿主状态"),
                ]
                .into_iter()
                .map(|(t, lbl)| {
                    let act = self.settings_tab == t;
                    div()
                        .id(SharedString::from(format!("aset-{lbl}")))
                        .cursor_pointer()
                        .px(px(10.))
                        .py(px(5.))
                        .rounded(px(6.))
                        .bg(c(if act { p.surface_soft } else { p.rail }))
                        .text_size(px(12.))
                        .font_medium()
                        .text_color(c(if act { p.ink } else { p.ink_muted }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings_tab = t;
                            cx.notify();
                        }))
                        .child(lbl)
                }),
            );

        let content: Div = match self.settings_tab {
            AuthorSettingsTab::Theme => div()
                .v_flex()
                .gap(px(12.))
                .child(field_label("主题配色", p))
                .child(div().h_flex().gap(px(8.)).children(
                    [CfThemeVariant::Dark, CfThemeVariant::Pure, CfThemeVariant::Warm]
                        .into_iter()
                        .map(|v| {
                            let act = self.theme == v;
                            div()
                                .id(SharedString::from(format!("ath-{v:?}")))
                                .flex_1()
                                .cursor_pointer()
                                .p(px(12.))
                                .rounded(px(8.))
                                .bg(c(if act { p.surface_soft } else { p.surface }))
                                .border_1()
                                .border_color(c(if act { p.ink } else { p.border }))
                                .text_size(px(12.5))
                                .font_medium()
                                .text_color(c(p.ink))
                                .on_click(cx.listener(move |this, _, _, cx| this.switch_theme(v, cx)))
                                .child(v.label())
                        }),
                )),
            AuthorSettingsTab::Drivers => div()
                .v_flex()
                .gap(px(10.))
                .child(field_label("本机已就绪的 AI 引擎", p))
                .child(div().v_flex().gap(px(6.)).children(
                    self.agent_drivers.iter().enumerate().map(|(di, drv)| {
                        let did = drv["manifest"]["id"].as_str().unwrap_or("").to_owned();
                        let dname = drv["manifest"]["name"].as_str().unwrap_or(&did).to_owned();
                        let avail = drv["available"].as_bool().unwrap_or(false);
                        let is_custom = did.starts_with("custom-");
                        let act = did == self.active_driver_id;
                        let did_sw = did.clone();
                        let did_rm = did.clone();
                        div()
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(8.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(if act { p.accent } else { p.border }))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(dot(if avail { p.ok } else { p.ink_muted }))
                                    .child(div().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child(dname)),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("drv-use-{di}")))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.switch_agent_driver(did_sw.clone(), cx);
                                            }))
                                            .child(if act {
                                                btn_mono(Some("check"), "当前使用", p).h(px(24.)).text_size(px(11.))
                                            } else {
                                                btn_outline(None, "切换使用", p).h(px(24.)).text_size(px(11.))
                                            }),
                                    )
                                    .when(is_custom, |d| {
                                        d.child(
                                            div()
                                                .id(SharedString::from(format!("drv-del-{di}")))
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.delete_custom_agent_driver(did_rm.clone(), cx);
                                                }))
                                                .child(btn_outline(None, "删除", p).h(px(24.)).text_size(px(11.))),
                                        )
                                    }),
                            )
                    }),
                )),
            AuthorSettingsTab::McpHub => div()
                .v_flex()
                .gap(px(10.))
                .child(field_label("AI 助手运行环境与工具连接状态", p))
                .child(if let Some(ref st) = self.agent_bridge_status {
                    render_human_json_cards("mcp-human", st, p, Some("AI 助手服务连接正常。"))
                } else {
                    div()
                        .p(px(14.))
                        .rounded(px(8.))
                        .bg(c(p.surface))
                        .border_1()
                        .border_color(c(p.border))
                        .text_size(px(12.5))
                        .text_color(c(p.ink_secondary))
                        .child("AI 助手运行正常，可直接打开右侧「AI 助手」开始对话。")
                }),
        };

        let body = div()
            .v_flex()
            .child(tab_bar)
            .child(div().p(px(18.)).child(content))
            .into_any_element();
        self.modal_shell(620.0, "设计台设置", None, body, None, cx)
    }

    fn render_new_card_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let body = div()
            .p(px(20.))
            .v_flex()
            .gap(px(12.))
            .child(field_label("卡带名称", p))
            .child(Input::new(&self.new_card_title_input))
            .child(field_label("目标与产出描述", p))
            .child(Input::new(&self.new_card_goal_input))
            .into_any_element();
        let footer = div()
            .w_full()
            .h_flex()
            .justify_end()
            .gap(px(8.))
            .child(
                div()
                    .id("nc-cancel")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_modal = AuthorModal::None;
                        cx.notify();
                    }))
                    .child(btn_outline(None, "取消", p).h(px(30.))),
            )
            .child(
                div()
                    .id("nc-submit")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.scaffold_new_card(window, cx);
                    }))
                    .child(btn_mono(Some("plus"), "生成卡带骨架", p).h(px(30.))),
            );
        self.modal_shell(520.0, "新建卡带", Some("从标准房间骨架快速创建新卡带".into()), body, Some(footer), cx)
    }

    fn render_delete_card_modal(&self, card_id: String, title: String, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let cid_c = card_id.clone();
        let body = div()
            .p(px(20.))
            .text_size(px(13.))
            .text_color(c(p.ink_secondary))
            .child(format!("确定永久删除卡带「{title}」({card_id}) 吗？此操作不可撤销。"))
            .into_any_element();
        let footer = div()
            .w_full()
            .h_flex()
            .justify_end()
            .gap(px(8.))
            .child(
                div()
                    .id("dc-cancel")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_modal = AuthorModal::None;
                        cx.notify();
                    }))
                    .child(btn_outline(None, "取消", p).h(px(30.))),
            )
            .child(
                div()
                    .id("dc-confirm")
                    .cursor_pointer()
                    .h(px(30.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .bg(c(p.err_soft))
                    .border_1()
                    .border_color(c(p.err_border))
                    .h_flex()
                    .items_center()
                    .text_size(px(12.5))
                    .font_semibold()
                    .text_color(c(p.err))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.delete_card_confirmed(cid_c.clone(), window, cx);
                    }))
                    .child("确认删除"),
            );
        self.modal_shell(480.0, "删除卡带", None, body, Some(footer), cx)
    }

    fn render_command_palette_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let q = self.cmd_search_input.read(cx).value().to_string().to_lowercase();
        let body = div()
            .p(px(14.))
            .v_flex()
            .gap(px(8.))
            .child(Input::new(&self.cmd_search_input))
            .child(
                div()
                    .max_h(px(340.))
                    .v_flex()
                    .gap(px(2.))
                    .children(self.metro_nodes.iter().enumerate().filter(|(_, n)| {
                        q.is_empty()
                            || n.label.to_lowercase().contains(&q)
                            || n.id.to_lowercase().contains(&q)
                    }).map(|(idx, n)| {
                        div()
                            .id(SharedString::from(format!("cmd-step-{idx}")))
                            .cursor_pointer()
                            .h(px(34.))
                            .px(px(10.))
                            .rounded(px(6.))
                            .h_flex()
                            .items_center()
                            .gap(px(10.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_step_idx = idx;
                                this.active_modal = AuthorModal::None;
                                this.focus_canvas_on_step(idx);
                                this.load_selected_step_trial(cx);
                                cx.notify();
                            }))
                            .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child(format!("{:02}", idx + 1)))
                            .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child(n.label.clone()))
                            .child(div().ml_auto().text_size(px(11.)).text_color(c(p.ink_muted)).child(n.id.clone()))
                    }))
                    .overflow_y_scrollbar(),
            )
            .into_any_element();
        self.modal_shell(520.0, "快速跳转步骤", None, body, None, cx)
    }

    fn render_image_fullscreen_modal(&self, title: String, path: String, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let p_open = path.clone();
        let body = div()
            .h(px(600.))
            .p(px(14.))
            .bg(c(p.recess))
            .child(img(PathBuf::from(&path)).w_full().h_full().object_fit(ObjectFit::Contain))
            .into_any_element();
        let footer = div()
            .w_full()
            .h_flex()
            .justify_between()
            .child(div().truncate().text_size(px(11.5)).text_color(c(p.ink_muted)).child(path))
            .child(
                div()
                    .id("img-open-os")
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, _| {
                        let _ = open_file_in_os(&p_open);
                    }))
                    .child(btn_outline(Some("folder-open"), "在系统中打开", p).h(px(28.))),
            );
        self.modal_shell(1040.0, title, None, body, Some(footer), cx)
    }

    fn render_compile_preview_modal(&self, title: String, content: String, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let body = div()
            .h(px(480.))
            .bg(c(p.page))
            .overflow_hidden()
            .child(
                div()
                    .size_full()
                    .p(px(18.))
                    .child(if let Ok(val) = serde_json::from_str::<Value>(&content) {
                        render_human_json_cards("preset-compile-human", &val, p, None)
                            .into_any_element()
                    } else {
                        selectable_markdown("preset-compile-md", content)
                    })
                    .overflow_y_scrollbar(),
            )
            .into_any_element();
        self.modal_shell(820.0, title, Some("当前生效方案的人类可读总览".into()), body, None, cx)
    }
}
