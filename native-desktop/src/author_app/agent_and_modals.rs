//! 作者设计台：全功能左侧 ACP AI 代理中枢（全 6 种 /slash 富卡片、思考/工具过程、可划选 Markdown、内联图库、模型/驱动选择器、附件上传、全屏双栏、自动滚底、断线重连）+ 全部弹窗（步骤解剖、数据仓策展+sources编排、媒体仓缩略图上传锁定删除、文档仓富文本预览、带行号源码查看器、运行态镜像、卡带删除、三分页设置与 MCP 中心）。

use crate::author_app::AuthorDeskApp;
use crate::author_app::state::*;
use crate::runtime_app::state::{format_epoch_short, open_file_in_os};
use crate::theme::{CfThemeVariant, c};
use crate::widgets::{
    format_numbered_code, icon_label, lucide_icon, micro_badge, micro_icon_badge,
    selectable_code_block, selectable_markdown, status_dot,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, Input};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, StyledExt};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ObjectFit,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage as _, Window, div,
    img, px, rgba,
};
use serde_json::{Value, json};
use std::path::PathBuf;

impl AuthorDeskApp {
    /// 全功能左侧 ACP AI 代理协同中枢（默认收起 0px，支持调宽与一键全屏）
    pub fn render_agent_drawer(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let card_title = self.card_json["title"]
            .as_str()
            .unwrap_or(&self.selected_card_id)
            .to_owned();
        let host_ok = self
            .agent_bridge_status
            .as_ref()
            .and_then(|s| s["ok"].as_bool())
            .unwrap_or(true);
        let active_drv_name = self.driver_display_name(&self.active_driver_id);
        let perm_label = if self.agent_perm_mode == "safe_tune" {
            "安全微调档"
        } else {
            "卡带开发档"
        };
        let is_disconnected = self.agent_status_text.contains("断开")
            || self.agent_status_text.contains("异常")
            || self.agent_status_text.contains("待机");

        // 从 session_meta 提取当前模型与可选模型列表
        let cur_model = self
            .agent_session_meta
            .as_ref()
            .and_then(|m| {
                m["current_model"]
                    .as_str()
                    .or_else(|| m["model"].as_str())
                    .or_else(|| m["config"]["model"].as_str())
            })
            .unwrap_or("")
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
                        let id = x["id"].as_str().or_else(|| x["value"].as_str()).or_else(|| x.as_str())?;
                        let name = x["name"].as_str().or_else(|| x["label"].as_str()).unwrap_or(id);
                        Some((id.to_owned(), name.to_owned()))
                    })
                    .collect()
            })
            .unwrap_or_default();

        // 1. 品牌与宿主连接状态顶条（含宽度调节 + 全屏双栏切换 + 收起）
        let brand_bar = div()
            .flex_shrink_0()
            .px(px(12.))
            .py(px(9.))
            .bg(c(p.surface))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .child(
                div()
                    .min_w_0()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(24.))
                            .h(px(24.))
                            .flex_shrink_0()
                            .rounded(px(7.))
                            .bg(c(p.accent))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(lucide_icon("workflow", 13.5, 0xFFFFFF)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .v_flex()
                            .child(div().font_bold().text_xs().text_color(c(p.ink)).child("CartridgeFlow"))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child(card_title)),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .h_flex()
                    .items_center()
                    .gap(px(3.))
                    .child(
                        div()
                            .px(px(7.))
                            .py(px(2.))
                            .rounded(px(99.))
                            .bg(c(if host_ok { p.ok_soft } else { p.warn_soft }))
                            .border_1()
                            .border_color(c(if host_ok { p.ok_border } else { p.warn_border }))
                            .h_flex()
                            .items_center()
                            .gap(px(4.))
                            .child(status_dot(if host_ok { p.ok } else { p.warn }))
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(if host_ok { p.ok } else { p.warn }))
                                    .child(if host_ok { "宿主已连" } else { "待连接" }),
                            ),
                    )
                    .when(!self.agent_fullscreen, |d| {
                        d.child(
                            Button::new("ag-narrow")
                                .xsmall()
                                .ghost()
                                .label("‹")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.prefs.author_agent_width = (this.prefs.author_agent_width - 44.0).max(320.0);
                                    this.save_prefs();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ag-wide")
                                .xsmall()
                                .ghost()
                                .label("›")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.prefs.author_agent_width = (this.prefs.author_agent_width + 44.0).min(640.0);
                                    this.save_prefs();
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new("ag-full-toggle")
                            .xsmall()
                            .ghost()
                            .label(if self.agent_fullscreen { "退出全屏" } else { "⤢" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.agent_fullscreen = !this.agent_fullscreen;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("ag-close")
                            .xsmall()
                            .ghost()
                            .label("收起")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.agent_fullscreen = false;
                                this.prefs.author_agent_open = false;
                                this.save_prefs();
                                cx.notify();
                            })),
                    ),
            );

        // 2. Agent / CLI 切换 + 实时状态条
        let mode_strip = div()
            .flex_shrink_0()
            .px(px(12.))
            .py(px(7.))
            .bg(c(p.surface_soft))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .h_flex()
                    .gap(px(4.))
                    .children([(AgentPaneTab::Agent, "sparkles", "Agent"), (AgentPaneTab::Cli, "terminal", "CLI")].into_iter().map(|(tab, icon_name, lbl)| {
                        let act = self.agent_tab == tab;
                        let col = if act { p.ink } else { p.ink_muted };
                        div()
                            .id(SharedString::from(format!("ag-tab-{lbl}")))
                            .cursor_pointer()
                            .px(px(9.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(c(if act { p.surface } else { p.surface_soft }))
                            .border_1()
                            .border_color(c(if act { p.border_strong } else { p.surface_soft }))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(col))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.agent_tab = tab;
                                if tab == AgentPaneTab::Cli && this.agent_terminal_spec.is_none() {
                                    this.launch_agent_cli_terminal(false, cx);
                                }
                                cx.notify();
                            }))
                            .child(icon_label(icon_name, 12.0, col, lbl, 4.5))
                    })),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(5.))
                    .child(status_dot(if self.agent_streaming {
                        p.accent
                    } else if is_disconnected {
                        p.warn
                    } else {
                        p.ok
                    }))
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ink_secondary))
                            .child(self.agent_status_text.clone()),
                    ),
            );

        // 3. 会话管理条（多会话切换 + 新建 + 续接 + 停用 + 删除 + 存快照 + 回溯）
        let active_sid_for_ops = self.active_session_id.clone();
        let session_bar = div()
            .flex_shrink_0()
            .px(px(10.))
            .py(px(7.))
            .bg(c(p.rail))
            .border_b_1()
            .border_color(c(p.border))
            .v_flex()
            .gap(px(6.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_flex()
                            .flex_wrap()
                            .gap(px(4.))
                            .children(self.agent_sessions.iter().take(6).enumerate().map(|(i, s)| {
                                let sid = s["session_id"].as_str().unwrap_or("").to_owned();
                                let act = self.active_session_id.as_deref() == Some(sid.as_str());
                                let raw_lbl = s["last_user_message"]
                                    .as_str()
                                    .filter(|x| !x.trim().is_empty())
                                    .or_else(|| s["title"].as_str())
                                    .unwrap_or("新会话");
                                let short: String = if raw_lbl.chars().count() > 10 {
                                    format!("{}…", raw_lbl.chars().take(9).collect::<String>())
                                } else {
                                    raw_lbl.to_owned()
                                };
                                let sid_c = sid.clone();
                                div()
                                    .id(SharedString::from(format!("ag-sess-{i}")))
                                    .cursor_pointer()
                                    .px(px(7.))
                                    .py(px(3.))
                                    .rounded(px(6.))
                                    .bg(c(if act { p.accent_soft } else { p.surface }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else { p.border }))
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.select_agent_session(sid_c.clone(), cx);
                                    }))
                                    .child(format!("#{} {short}", i + 1))
                            })),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .h_flex()
                            .gap(px(3.))
                            .child(
                                Button::new("ag-new-sess")
                                    .xsmall()
                                    .ghost()
                                    .label("+ 新会话")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.start_new_agent_session(None, cx);
                                    })),
                            )
                            .child(
                                Button::new("ag-save-cp")
                                    .xsmall()
                                    .ghost()
                                    .label("存快照")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_agent_checkpoint(cx);
                                    })),
                            )
                            .when(!self.agent_checkpoints.is_empty(), |d| {
                                let cp_cnt = self.agent_checkpoints.len();
                                d.child(
                                    Button::new("ag-toggle-cp")
                                        .xsmall()
                                        .ghost()
                                        .label(format!("回溯({cp_cnt})"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.agent_checkpoints_open = !this.agent_checkpoints_open;
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            )
            .when_some(active_sid_for_ops.clone(), |d, sid| {
                let sid_r = sid.clone();
                let sid_st = sid.clone();
                let sid_del = sid;
                d.child(
                    div()
                        .v_flex()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_xs()
                                .text_color(c(if is_disconnected { p.warn } else { p.ink_muted }))
                                .child(if is_disconnected { "会话已断开，可重连续接或分叉实验" } else { "当前会话操作" }),
                        )
                        .child(
                            div()
                                .h_flex()
                                .flex_wrap()
                                .gap(px(3.))
                                .when(is_disconnected, |x| {
                                    x.child(
                                        Button::new("ag-sess-resume")
                                            .xsmall()
                                            .primary()
                                            .label("重连")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.resume_agent_session(sid_r.clone(), false, cx);
                                            })),
                                    )
                                })
                                .child(
                                    Button::new("ag-sess-fork")
                                        .xsmall()
                                        .ghost()
                                        .label("分叉")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.fork_agent_session(cx);
                                        })),
                                )
                                .child(
                                    Button::new("ag-sess-branch-main")
                                        .xsmall()
                                        .ghost()
                                        .label("主分支")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.restore_agent_branch("main".into(), cx);
                                        })),
                                )
                                .child(
                                    Button::new("ag-sess-stop")
                                        .xsmall()
                                        .ghost()
                                        .label("停用")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.stop_agent_session(sid_st.clone(), cx);
                                        })),
                                )
                                .child(
                                    Button::new("ag-sess-del")
                                        .xsmall()
                                        .ghost()
                                        .label("删除")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.delete_agent_session(sid_del.clone(), cx);
                                        })),
                                ),
                        ),
                )
            })
            .when(self.agent_checkpoints_open && !self.agent_checkpoints.is_empty(), |d| {
                d.child(
                    div()
                        .p(px(8.))
                        .rounded(px(8.))
                        .bg(c(p.surface))
                        .border_1()
                        .border_color(c(p.border))
                        .v_flex()
                        .gap(px(5.))
                        .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("时光检查点回溯（点击还原卡带+对话）"))
                        .children(self.agent_checkpoints.iter().rev().take(8).enumerate().map(|(i, cp)| {
                            let cpid = cp["checkpoint_id"].as_str().unwrap_or("").to_owned();
                            let title = cp["title"].as_str().unwrap_or(&cpid).to_owned();
                            let seq = cp["seq"].as_u64().unwrap_or(i as u64);
                            let cpid_c = cpid.clone();
                            div()
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .child(div().text_xs().text_color(c(p.ink)).child(format!("#{seq} {title}")))
                                .child(
                                    Button::new(SharedString::from(format!("cp-res-{i}")))
                                        .xsmall()
                                        .ghost()
                                        .label("还原")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.restore_agent_checkpoint(cpid_c.clone(), window, cx);
                                        })),
                                )
                        })),
                )
            });

        // 4. 中间主区（CLI 终端面板 或 Agent 富媒体对话流）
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
                        .unwrap_or_else(|| serde_json::to_string_pretty(ts).unwrap_or_default())
                })
                .unwrap_or_else(|| format!("等待加载 {active_drv_name} 特调 CLI 命令…"));
            let cmd_cp = cmd_preview.clone();
            div()
                .flex_1()
                .min_h_0()
                .p(px(12.))
                .v_flex()
                .gap(px(10.))
                .child(
                    div()
                        .p(px(12.))
                        .rounded(px(9.))
                        .bg(c(p.surface))
                        .border_1()
                        .border_color(c(p.border))
                        .v_flex()
                        .gap(px(8.))
                        .child(div().text_xs().font_bold().text_color(c(p.ink)).child("零污染外弹原生 CLI 终端"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(c(p.ink_secondary))
                                .child("自动注入当前卡带一跳 JSON 索引与 author-mcp 10 工具，不改写本机全局 CLI 配置。"),
                        )
                        .child(
                            div()
                                .p(px(9.))
                                .rounded(px(7.))
                                .bg(c(p.rail))
                                .border_1()
                                .border_color(c(p.border))
                                .child(selectable_code_block("cli-cmd-code", "sh", &cmd_preview)),
                        )
                        .child(
                            div()
                                .h_flex()
                                .gap(px(6.))
                                .child(
                                    Button::new("cli-pop-btn")
                                        .small()
                                        .primary()
                                        .label("弹出原生 CLI 窗口")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.launch_agent_cli_terminal(true, cx);
                                        })),
                                )
                                .child(
                                    Button::new("cli-refresh-btn")
                                        .small()
                                        .ghost()
                                        .label("刷新命令")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.launch_agent_cli_terminal(false, cx);
                                        })),
                                )
                                .child(
                                    Button::new("cli-copy-btn")
                                        .small()
                                        .ghost()
                                        .label("复制命令")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.copy_text(cmd_cp.clone(), "CLI 启动命令", cx);
                                        })),
                                ),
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
                .p(px(10.))
                .v_flex()
                .gap(px(8.))
                .track_scroll(&self.agent_scroll)
                .vertical_scrollbar(&self.agent_scroll)
                .when(self.agent_messages.is_empty(), |d| {
                    d.child(
                        div()
                            .p(px(12.))
                            .rounded(px(10.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border))
                            .v_flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_xs().font_bold().text_color(c(p.ink)).child("CF 适配宿主已就绪"))
                                    .child(micro_badge(active_drv_name.clone(), p.accent, p.accent_soft, p.accent_border)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_secondary))
                                    .child(format!(
                                        "已挂载当前卡带一跳 JSON 索引与 author-mcp 10 工具（{perm_label}）。所有回复支持原生 Markdown 与鼠标划选复制："
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(5.))
                                    .children(
                                        ["解读当前卡带流程与插槽", "检查当前步骤产出并给优化建议", "/usage", "/sessions", "/model"]
                                            .into_iter()
                                            .enumerate()
                                            .map(|(qi, qtxt)| {
                                                div()
                                                    .id(SharedString::from(format!("ag-quick-{qi}")))
                                                    .cursor_pointer()
                                                    .px(px(8.))
                                                    .py(px(4.))
                                                    .rounded(px(7.))
                                                    .bg(c(p.accent_soft))
                                                    .border_1()
                                                    .border_color(c(p.accent_border))
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(c(p.accent))
                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                        this.send_agent_prompt(Some(qtxt.to_owned()), window, cx);
                                                    }))
                                                    .child(qtxt)
                                            }),
                                    ),
                            ),
                    )
                })
                .children(self.agent_messages.iter().enumerate().map(|(mi, m)| {
                    self.render_agent_message_card(mi, m, cx)
                }))
                .when(self.agent_streaming, |d| {
                    d.child(
                        div()
                            .p(px(9.))
                            .rounded(px(8.))
                            .bg(c(p.accent_soft))
                            .border_1()
                            .border_color(c(p.accent_border))
                            .v_flex()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(p.accent))
                                    .child(format!("⏳ {}", self.agent_status_text)),
                            )
                            .when(!self.agent_live_thinking.is_empty(), |x| {
                                let preview: String = self.agent_live_thinking.chars().rev().take(240).collect::<String>().chars().rev().collect();
                                x.child(div().text_xs().text_color(c(p.ink_muted)).child(format!("思考轨迹：{preview}")))
                            })
                            .when(!self.agent_live_tools.is_empty(), |x| {
                                x.child(div().flex().flex_wrap().gap(px(4.)).children(
                                    self.agent_live_tools.iter().map(|(t, st)| {
                                        micro_badge(format!("🔧 {t} · {st}"), p.info, p.surface, p.border)
                                    }),
                                ))
                            }),
                    )
                })
                .into_any_element()
        };

        // 5. 底部输入与高频控制坞（驱动选择器弹出层 + 实时模型切换 + 附件上传 + 斜杠菜单）
        let drawer_w = self.prefs.author_agent_width.clamp(320.0, 640.0);
        let mut root_drawer = div()
            .h_full()
            .overflow_hidden()
            .bg(c(p.rail))
            .border_r_1()
            .border_color(c(p.border))
            .v_flex();
        if self.agent_fullscreen {
            root_drawer = root_drawer.flex_1().min_w_0();
        } else {
            root_drawer = root_drawer.w(px(drawer_w));
        }

        root_drawer
            .child(brand_bar)
            .child(mode_strip)
            .child(session_bar)
            // 权限审批待确认卡（动态渲染 perm["options"]，支持全部权限选项）
            .when_some(self.agent_pending_perm.clone(), |d, perm| {
                let req_id = perm["request_id"].as_str().unwrap_or("").to_owned();
                let title = perm["title"].as_str().unwrap_or("代理请求权限确认").to_owned();
                let desc = perm["description"].as_str().unwrap_or("").to_owned();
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
                        .m(px(10.))
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(c(p.warn_soft))
                        .border_1()
                        .border_color(c(p.warn_border))
                        .v_flex()
                        .gap(px(6.))
                        .child(div().text_xs().font_semibold().text_color(c(p.warn)).child(title))
                        .when(!desc.is_empty(), |x| {
                            x.child(div().text_xs().text_color(c(p.ink_secondary)).child(desc))
                        })
                        .child(div().h_flex().flex_wrap().gap(px(6.)).children(
                            opts.into_iter().enumerate().map(|(oi, (oid, olbl))| {
                                let rid_c = req_id.clone();
                                let btn = Button::new(SharedString::from(format!("perm-opt-{oi}")))
                                    .xsmall()
                                    .label(olbl);
                                let btn = if oi == 0 { btn.primary() } else { btn.ghost() };
                                btn.on_click(cx.listener(move |this, _, _, cx| {
                                    this.reply_agent_permission(rid_c.clone(), oid.clone(), cx);
                                }))
                            }),
                        )),
                )
            })
            // 拾取槽 / 批注 / 附件待发芯片区
            .when(
                self.picked_context.is_some()
                    || !self.pending_annotation_ids.is_empty()
                    || !self.pending_attachments.is_empty(),
                |d| {
                    d.child(
                        div()
                            .mx(px(10.))
                            .mt(px(8.))
                            .p(px(8.))
                            .rounded(px(7.))
                            .bg(c(p.accent_soft))
                            .border_1()
                            .border_color(c(p.accent_border))
                            .v_flex()
                            .gap(px(4.))
                            .when_some(self.picked_context.clone(), |x, (lbl, _)| {
                                x.child(
                                    div()
                                        .h_flex()
                                        .justify_between()
                                        .text_xs()
                                        .child(format!("🎯 拾取：{lbl}"))
                                        .child(
                                            Button::new("clr-picked")
                                                .xsmall()
                                                .ghost()
                                                .label("×")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.picked_context = None;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                            })
                            .when(!self.pending_annotation_ids.is_empty(), |x| {
                                x.child(
                                    div()
                                        .h_flex()
                                        .justify_between()
                                        .text_xs()
                                        .child(format!("📌 已附带 {} 条图片框选批注", self.pending_annotation_ids.len()))
                                        .child(
                                            Button::new("clr-anns")
                                                .xsmall()
                                                .ghost()
                                                .label("×")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.pending_annotation_ids.clear();
                                                    cx.notify();
                                                })),
                                        ),
                                )
                            })
                            .when(!self.pending_attachments.is_empty(), |x| {
                                x.child(
                                    div()
                                        .h_flex()
                                        .justify_between()
                                        .text_xs()
                                        .child(format!("📎 已挂载 {} 个本地附件", self.pending_attachments.len()))
                                        .child(
                                            Button::new("clr-atts")
                                                .xsmall()
                                                .ghost()
                                                .label("×")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.pending_attachments.clear();
                                                    cx.notify();
                                                })),
                                        ),
                                )
                            }),
                    )
                },
            )
            .child(stage_body)
            .child(
                div()
                    .flex_shrink_0()
                    .p(px(10.))
                    .bg(c(p.surface))
                    .border_t_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(7.))
                    // 驱动选择展开面板（查看全部驱动及可用状态）
                    .when(self.agent_driver_menu_open, |d| {
                        d.child(
                            div()
                                .p(px(8.))
                                .rounded(px(8.))
                                .bg(c(p.rail))
                                .border_1()
                                .border_color(c(p.border))
                                .v_flex()
                                .gap(px(4.))
                                .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("选择外部 Agent 驱动"))
                                .children(self.agent_drivers.iter().enumerate().map(|(di, drv)| {
                                    let did = drv["manifest"]["id"].as_str().unwrap_or("").to_owned();
                                    let dname = drv["manifest"]["name"].as_str().unwrap_or(&did).to_owned();
                                    let avail = drv["available"].as_bool().unwrap_or(false);
                                    let act = did == self.active_driver_id;
                                    let did_c = did.clone();
                                    div()
                                        .id(SharedString::from(format!("ag-drv-pick-{di}")))
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(5.))
                                        .rounded(px(6.))
                                        .bg(c(if act { p.accent_soft } else { p.surface }))
                                        .border_1()
                                        .border_color(c(if act { p.accent_border } else { p.border }))
                                        .h_flex()
                                        .items_center()
                                        .justify_between()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.agent_driver_menu_open = false;
                                            this.switch_agent_driver(did_c.clone(), cx);
                                        }))
                                        .child(div().text_xs().font_semibold().text_color(c(if act { p.accent } else { p.ink })).child(dname))
                                        .child(micro_badge(
                                            if avail { "已就绪" } else { "未检测" },
                                            if avail { p.ok } else { p.ink_muted },
                                            if avail { p.ok_soft } else { p.recess },
                                            if avail { p.ok_border } else { p.border },
                                        ))
                                })),
                        )
                    })
                    // 模型快捷切换面板（agent_session_set_config）
                    .when(self.agent_model_menu_open && !avail_models.is_empty(), |d| {
                        d.child(
                            div()
                                .p(px(8.))
                                .rounded(px(8.))
                                .bg(c(p.rail))
                                .border_1()
                                .border_color(c(p.border))
                                .flex()
                                .flex_wrap()
                                .gap(px(4.))
                                .children(avail_models.iter().enumerate().map(|(mi, (mid, mname))| {
                                    let act = mid == &cur_model;
                                    let mid_c = mid.clone();
                                    div()
                                        .id(SharedString::from(format!("ag-mdl-pick-{mi}")))
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(4.))
                                        .rounded(px(6.))
                                        .bg(c(if act { p.accent_soft } else { p.surface }))
                                        .border_1()
                                        .border_color(c(if act { p.accent_border } else { p.border }))
                                        .text_xs()
                                        .text_color(c(if act { p.accent } else { p.ink }))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.agent_model_menu_open = false;
                                            this.set_agent_session_config("model", None, mid_c.clone(), cx);
                                        }))
                                        .child(mname.clone())
                                })),
                        )
                    })
                    // `/` 命令板
                    .when(self.agent_slash_open && !self.agent_commands.is_empty(), |d| {
                        d.child(
                            div()
                                .p(px(6.))
                                .rounded(px(7.))
                                .bg(c(p.rail))
                                .border_1()
                                .border_color(c(p.border))
                                .flex()
                                .flex_wrap()
                                .gap(px(4.))
                                .children(self.agent_commands.iter().take(12).enumerate().map(|(ci, cmd)| {
                                    let cname = cmd["name"]
                                        .as_str()
                                        .or_else(|| cmd["command"].as_str())
                                        .unwrap_or("")
                                        .to_owned();
                                    let full = if cname.starts_with('/') { cname } else { format!("/{cname}") };
                                    let full_c = full.clone();
                                    div()
                                        .id(SharedString::from(format!("ag-cmd-{ci}")))
                                        .cursor_pointer()
                                        .px(px(7.))
                                        .py(px(3.))
                                        .rounded(px(5.))
                                        .bg(c(p.surface))
                                        .border_1()
                                        .border_color(c(p.border))
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(c(p.accent))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.send_agent_prompt(Some(full_c.clone()), window, cx);
                                        }))
                                        .child(full)
                                })),
                        )
                    })
                    .child(
                        div()
                            .h_flex()
                            .gap(px(6.))
                            .child(div().flex_1().child(Input::new(&self.agent_prompt_input).small()))
                            .child(
                                Button::new("ag-send-btn")
                                    .small()
                                    .primary()
                                    .label(if self.agent_streaming { "停止" } else { "发送 ↵" })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if this.agent_streaming {
                                            this.cancel_agent_prompt(cx);
                                            return;
                                        }
                                        this.send_agent_prompt(None, window, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(4.))
                            .child(
                                div()
                                    .h_flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .id("ag-driver-menu-btn")
                                            .cursor_pointer()
                                            .px(px(8.))
                                            .py(px(3.))
                                            .rounded(px(6.))
                                            .bg(c(p.surface_soft))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(c(p.ink))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.agent_driver_menu_open = !this.agent_driver_menu_open;
                                                this.agent_model_menu_open = false;
                                                cx.notify();
                                            }))
                                            .child(format!("★ {active_drv_name} ▾")),
                                    )
                                    .when(!cur_model.is_empty() || !avail_models.is_empty(), |d| {
                                        let m_lbl = if cur_model.is_empty() { "模型".into() } else { cur_model.clone() };
                                        d.child(
                                            div()
                                                .id("ag-model-menu-btn")
                                                .cursor_pointer()
                                                .px(px(7.))
                                                .py(px(3.))
                                                .rounded(px(6.))
                                                .bg(c(p.surface_soft))
                                                .border_1()
                                                .border_color(c(p.border))
                                                .text_xs()
                                                .text_color(c(p.accent))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.agent_model_menu_open = !this.agent_model_menu_open;
                                                    this.agent_driver_menu_open = false;
                                                    cx.notify();
                                                }))
                                                .child(format!("{m_lbl} ▾")),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("ag-perm-toggle")
                                            .cursor_pointer()
                                            .px(px(7.))
                                            .py(px(3.))
                                            .rounded(px(6.))
                                            .bg(c(p.surface_soft))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .text_xs()
                                            .text_color(c(p.ink_secondary))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_agent_permission(cx);
                                            }))
                                            .child(perm_label),
                                    ),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(3.))
                                    .child(
                                        Button::new("ag-attach-file")
                                            .xsmall()
                                            .ghost()
                                            .label("📎")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.pick_agent_attachment(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ag-slash-toggle")
                                            .xsmall()
                                            .ghost()
                                            .label("/")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.agent_slash_open = !this.agent_slash_open;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("ag-pop-cli")
                                            .xsmall()
                                            .ghost()
                                            .label("CLI ↗")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.launch_agent_cli_terminal(true, cx);
                                            })),
                                    ),
                            ),
                    ),
            )
    }

    /// 渲染单条 AI 代理消息（含 thinking 块、tools 历史调用胶囊、可选中 Markdown、全部 6 种 `/slash` 富卡片、内联本地图预览、步骤/试跑跳转芯片）
    fn render_agent_message_card(&self, mi: usize, m: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let role = m["role"].as_str().unwrap_or("assistant");
        let sender = m["sender"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(match role {
                "user" => "你",
                "system" => "CF 适配宿主",
                _ => "AI 代理",
            })
            .to_owned();
        let ts = m["epoch"]
            .as_u64()
            .filter(|&e| e > 0)
            .map(format_epoch_short)
            .unwrap_or_default();
        let text = m["text"]
            .as_str()
            .or_else(|| m["content"].as_str())
            .unwrap_or("")
            .to_owned();
        let thinking = m["thinking"].as_str().unwrap_or("").trim().to_owned();
        let tools_arr = m["tools"].as_array().cloned().unwrap_or_default();
        let rich_card = m.get("rich_card").filter(|rc| rc.is_object()).cloned();
        let step_ref = m["step_id"].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
        let trial_ref = m["trial_id"].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
        let is_u = role == "user";
        let is_sys = role == "system";

        // 提取消息中已解析的本地图片路径（来自 resolved_chat_media 缓存）
        let inline_imgs: Vec<String> = self
            .resolved_chat_media
            .iter()
            .filter(|(raw, _)| text.contains(raw.as_str()))
            .map(|(_, abs)| abs.clone())
            .filter(|abs| std::path::Path::new(abs).is_file())
            .take(4)
            .collect();

        div()
            .p(px(10.))
            .rounded(px(9.))
            .bg(c(if is_u {
                p.accent_soft
            } else if is_sys {
                p.surface_soft
            } else {
                p.surface
            }))
            .border_1()
            .border_color(c(if is_u { p.accent_border } else { p.border }))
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
                            .font_bold()
                            .text_color(c(if is_u { p.accent } else { p.ink }))
                            .child(sender),
                    )
                    .child(div().text_xs().text_color(c(p.ink_muted)).child(ts)),
            )
            .when(!thinking.is_empty(), |d| {
                let short_th: String = thinking.chars().take(420).collect();
                d.child(
                    div()
                        .p(px(7.))
                        .rounded(px(6.))
                        .bg(c(p.rail))
                        .border_l_2()
                        .border_color(c(p.accent_border))
                        .text_xs()
                        .text_color(c(p.ink_muted))
                        .child(format!("💭 思考过程：{short_th}")),
                )
            })
            .when(!tools_arr.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap(px(4.)).children(
                    tools_arr.into_iter().take(12).map(|t| {
                        let name = t["title"]
                            .as_str()
                            .or_else(|| t["name"].as_str())
                            .unwrap_or("tool");
                        let st = t["status"].as_str().unwrap_or("done");
                        micro_badge(format!("🔧 {name} · {st}"), p.info, p.info_soft, p.border)
                    }),
                ))
            })
            .when(!text.is_empty(), |d| {
                d.child(selectable_markdown(
                    SharedString::from(format!("ag-msg-md-{mi}")),
                    text,
                ))
            })
            .when_some(rich_card, |d, rc| d.child(self.render_slash_rich_card(mi, &rc, cx)))
            .when(!inline_imgs.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap(px(6.)).children(
                    inline_imgs.into_iter().enumerate().map(|(ii, ip)| {
                        let ip_full = ip.clone();
                        div()
                            .id(SharedString::from(format!("chat-img-{mi}-{ii}")))
                            .w(px(136.))
                            .h(px(90.))
                            .cursor_pointer()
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
                            .child(img(PathBuf::from(&ip)).w_full().h_full().object_fit(ObjectFit::Cover))
                    }),
                ))
            })
            .when(step_ref.is_some() || trial_ref.is_some(), |d| {
                d.child(
                    div()
                        .pt(px(2.))
                        .h_flex()
                        .flex_wrap()
                        .gap(px(5.))
                        .when_some(step_ref, |row, sid| {
                            let sid_c = sid.clone();
                            row.child(
                                div()
                                    .id(SharedString::from(format!("msg-jump-step-{mi}")))
                                    .cursor_pointer()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(c(p.accent_soft))
                                    .border_1()
                                    .border_color(c(p.accent_border))
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(p.accent))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.jump_to_step_by_id(&sid_c, cx);
                                    }))
                                    .child(format!("定位到 {sid}")),
                            )
                        })
                        .when_some(trial_ref, |row, tid| {
                            let tid_c = tid.clone();
                            row.child(
                                div()
                                    .id(SharedString::from(format!("msg-jump-trial-{mi}")))
                                    .cursor_pointer()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(c(p.ok_soft))
                                    .border_1()
                                    .border_color(c(p.ok_border))
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(p.ok))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_trial_by_id(&tid_c, cx);
                                    }))
                                    .child(format!("查看 {tid}")),
                            )
                        }),
                )
            })
    }

    /// 完整渲染后端 `agent_host` 全部 6 种 `/slash` 富卡片（usage_card / sessions_card / config_card / auth_card / status_card / help_card）
    fn render_slash_rich_card(&self, mi: usize, rc: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let kind = rc["kind"].as_str().unwrap_or("");
        let mut card = div()
            .p(px(9.))
            .rounded(px(7.))
            .bg(c(p.rail))
            .border_1()
            .border_color(c(p.border))
            .v_flex()
            .gap(px(6.));

        match kind {
            "usage_card" => {
                let dname = rc["driver_name"].as_str().unwrap_or("Agent");
                let tier = rc["tier_name"].as_str().unwrap_or("默认档位");
                let desc = rc["description"].as_str().unwrap_or("");
                let ctx_used = rc["context_used"].as_u64();
                let ctx_size = rc["context_size"].as_u64();
                card = card.child(
                    div()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().font_bold().text_color(c(p.ink)).child(format!("{dname} 订阅配额")))
                        .child(micro_badge(tier.to_owned(), p.accent, p.accent_soft, p.accent_border)),
                );
                if !desc.is_empty() {
                    card = card.child(div().text_xs().text_color(c(p.ink_muted)).child(desc.to_owned()));
                }
                if let (Some(u), Some(s)) = (ctx_used, ctx_size) {
                    if s > 0 {
                        let pct = ((u as f64 / s as f64) * 100.0).min(100.0);
                        card = card.child(div().text_xs().text_color(c(p.ink_secondary)).child(format!("上下文窗口：{u} / {s} ({pct:.1}%)")));
                    }
                }
                if let Some(groups) = rc["groups"].as_array() {
                    for g in groups {
                        let gtitle = g["title"].as_str().or_else(|| g["name"].as_str()).unwrap_or("");
                        if !gtitle.is_empty() {
                            card = card.child(div().text_xs().font_semibold().text_color(c(p.ink_secondary)).child(gtitle.to_owned()));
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
                                card = card.child(div().text_xs().text_color(c(p.ink)).child(txt));
                            }
                        }
                    }
                }
                if let Some(raw) = rc["raw_text"].as_str().filter(|s| !s.trim().is_empty()) {
                    if rc["groups"].as_array().is_none_or(|a| a.is_empty()) {
                        card = card.child(selectable_code_block(SharedString::from(format!("rc-use-{mi}")), "text", raw));
                    }
                }
            }
            "sessions_card" => {
                let drv_id = rc["driver_id"].as_str().unwrap_or(&self.active_driver_id).to_owned();
                let cf_list = rc["cf_sessions"].as_array().cloned().unwrap_or_default();
                let native_list = rc["native_sessions"].as_array().cloned().unwrap_or_default();
                card = card.child(div().text_xs().font_bold().text_color(c(p.ink)).child("本卡带历史会话 & 驱动原生会话"));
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
                            .child(div().text_xs().text_color(c(p.ink)).child(format!("CF · {title}")))
                            .child(
                                Button::new(SharedString::from(format!("rc-cf-{mi}-{si}")))
                                    .xsmall()
                                    .ghost()
                                    .label("续接")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.resume_agent_session(sid_c.clone(), false, cx);
                                    })),
                            ),
                    );
                }
                for (ni, ns) in native_list.into_iter().take(8).enumerate() {
                    let nsid = ns["id"].as_str().or_else(|| ns["session_id"].as_str()).unwrap_or("").to_owned();
                    let ntitle = ns["title"].as_str().or_else(|| ns["summary"].as_str()).unwrap_or(&nsid).to_owned();
                    let drv_c = drv_id.clone();
                    let ntitle_c = ntitle.clone();
                    card = card.child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.))
                            .child(div().text_xs().text_color(c(p.ink_secondary)).child(format!("原生 · {ntitle}")))
                            .child(
                                Button::new(SharedString::from(format!("rc-nat-{mi}-{ni}")))
                                    .xsmall()
                                    .primary()
                                    .label("接入原生会话")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.attach_native_agent_session(drv_c.clone(), nsid.clone(), Some(ntitle_c.clone()), cx);
                                    })),
                            ),
                    );
                }
            }
            "config_card" => {
                let focus = rc["focus"].as_str().unwrap_or("model").to_owned();
                let meta = &rc["session_meta"];
                card = card.child(div().text_xs().font_bold().text_color(c(p.ink)).child(format!("实时热切换 ({focus})")));
                if let Some(note) = rc["note"].as_str().filter(|s| !s.is_empty()) {
                    card = card.child(div().text_xs().text_color(c(p.ink_muted)).child(note.to_owned()));
                }
                let models = meta["models"]
                    .as_array()
                    .or_else(|| meta["available_models"].as_array())
                    .cloned()
                    .unwrap_or_default();
                let modes = meta["modes"]
                    .as_array()
                    .or_else(|| meta["available_modes"].as_array())
                    .cloned()
                    .unwrap_or_default();
                let items = if focus == "mode" && !modes.is_empty() { modes } else { models };
                if !items.is_empty() {
                    let kind_c = focus.clone();
                    card = card.child(div().flex().flex_wrap().gap(px(5.)).children(
                        items.into_iter().enumerate().map(|(ci, it)| {
                            let val = it["id"].as_str().or_else(|| it["value"].as_str()).or_else(|| it.as_str()).unwrap_or("").to_owned();
                            let lbl = it["name"].as_str().or_else(|| it["label"].as_str()).unwrap_or(&val).to_owned();
                            let k_click = kind_c.clone();
                            Button::new(SharedString::from(format!("rc-cfg-{mi}-{ci}")))
                                .xsmall()
                                .ghost()
                                .label(lbl)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_agent_session_config(&k_click, None, val.clone(), cx);
                                }))
                        }),
                    ));
                }
            }
            "auth_card" => {
                let action = rc["action"].as_str().unwrap_or("auth");
                let cmd_line = rc["command_line"].as_str().unwrap_or("").to_owned();
                let note = rc["note"].as_str().or_else(|| rc["detail"].as_str()).unwrap_or("").to_owned();
                card = card.child(div().text_xs().font_bold().text_color(c(p.ink)).child(format!("认证操作 · {action}")));
                if !note.is_empty() {
                    card = card.child(div().text_xs().text_color(c(p.ink_secondary)).child(note));
                }
                if !cmd_line.is_empty() {
                    let cp = cmd_line.clone();
                    card = card
                        .child(selectable_code_block(SharedString::from(format!("rc-auth-{mi}")), "sh", &cmd_line))
                        .child(
                            Button::new(SharedString::from(format!("rc-auth-cp-{mi}")))
                                .xsmall()
                                .ghost()
                                .label("复制登录命令")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_text(cp.clone(), "登录命令", cx);
                                })),
                        );
                }
            }
            "status_card" => {
                let dname = rc["driver_name"].as_str().unwrap_or("");
                let rpath = rc["resolved_path"].as_str().unwrap_or("内置/未定位");
                let cid = rc["card_id"].as_str().unwrap_or("");
                let auth_txt = rc["auth_status_text"].as_str().unwrap_or("");
                card = card
                    .child(div().text_xs().font_bold().text_color(c(p.ink)).child(format!("运行状态 · {dname}")))
                    .child(div().text_xs().text_color(c(p.ink_secondary)).child(format!("可执行路径：{rpath}")))
                    .child(div().text_xs().text_color(c(p.ink_secondary)).child(format!("当前卡带：{cid}")));
                if !auth_txt.is_empty() {
                    card = card.child(div().text_xs().text_color(c(p.ok)).child(format!("账号状态：{auth_txt}")));
                }
            }
            "help_card" => {
                let mut cmds: Vec<String> = Vec::new();
                for key in ["host_commands", "agent_commands"] {
                    if let Some(arr) = rc[key].as_array() {
                        for c_obj in arr {
                            if let Some(n) = c_obj["name"].as_str().or_else(|| c_obj["command"].as_str()) {
                                let full = if n.starts_with('/') { n.to_owned() } else { format!("/{n}") };
                                if !cmds.contains(&full) {
                                    cmds.push(full);
                                }
                            }
                        }
                    }
                }
                card = card
                    .child(div().text_xs().font_bold().text_color(c(p.ink)).child("可用斜杠命令（点击直发）"))
                    .child(div().flex().flex_wrap().gap(px(5.)).children(
                        cmds.into_iter().enumerate().map(|(hi, cstr)| {
                            let cs = cstr.clone();
                            Button::new(SharedString::from(format!("rc-hlp-{mi}-{hi}")))
                                .xsmall()
                                .ghost()
                                .label(cstr)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.send_agent_prompt(Some(cs.clone()), window, cx);
                                }))
                        }),
                    ));
            }
            _ => {
                let pretty = serde_json::to_string_pretty(rc).unwrap_or_default();
                card = card.child(selectable_code_block(SharedString::from(format!("rc-gen-{mi}")), "json", &pretty));
            }
        }
        card
    }

    pub fn render_author_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let inner = match self.active_modal.clone() {
            AuthorModal::None => return div().into_any_element(),
            AuthorModal::CommandPalette => self.render_cmd_palette(cx),
            AuthorModal::CardPresetMenu => self.render_card_preset_modal(cx),
            AuthorModal::DeployExport => self.render_deploy_modal(cx),
            AuthorModal::NewCard => self.render_new_card_modal(cx),
            AuthorModal::ConfirmDeleteCard { card_id, title } => self.render_delete_card_confirm_modal(card_id, title, cx),
            AuthorModal::StepInspector { step_idx } => self.render_step_inspector_modal(step_idx, cx),
            AuthorModal::VaultDocs { vault_id, title } => self.render_docs_vault_modal(vault_id, title, cx),
            AuthorModal::VaultDatastore { vault_id, title } => self.render_datastore_modal(vault_id, title, window, cx),
            AuthorModal::VaultMedia { vault_id, title } => self.render_media_vault_modal(vault_id, title, cx),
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
            AuthorModal::Settings => self.render_author_settings_modal(cx),
            AuthorModal::RuntimeMirror => self.render_runtime_mirror_modal(cx),
            AuthorModal::CardEnterpriseAudit { loading, report } => {
                self.render_card_enterprise_audit_modal(loading, report, cx)
            }
            AuthorModal::PresetCompilePreview { title, content } => {
                let cp = content.clone();
                self.a_modal_shell(
                    title,
                    860.0,
                    div()
                        .v_flex()
                        .gap(px(8.))
                        .child(div().text_xs().text_color(c(p.ink_muted)).child("以下为后端 `author_preset_compile` 编译生成的真实执行计划（含步骤旁路、模式与最终覆盖入参）："))
                        .child(selectable_code_block("preset-compile-preview-json", "json", &content)),
                    div().h_flex().child(
                        Button::new("pc-copy-json")
                            .small()
                            .primary()
                            .label("复制编译结果 JSON")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_text(cp.clone(), "预设编译 JSON", cx);
                            })),
                    ),
                    cx,
                )
            }
            AuthorModal::ImageFullscreen { title, path } => {
                let p_open = path.clone();
                let p_rev = path.clone();
                self.a_modal_shell(
                    title,
                    1120.0,
                    div()
                        .h(px(620.))
                        .rounded(px(8.))
                        .bg(c(p.gallery_frame))
                        .p(px(10.))
                        .child(img(PathBuf::from(&path)).w_full().h_full().object_fit(ObjectFit::Contain)),
                    div()
                        .h_flex()
                        .gap(px(8.))
                        .child(
                            Button::new("imgf-os")
                                .small()
                                .ghost()
                                .label("外部看图")
                                .on_click(move |_, _, _| open_file_in_os(&p_open)),
                        )
                        .child(
                            Button::new("imgf-dir")
                                .small()
                                .ghost()
                                .label("定位目录")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_local_file_via_backend(p_rev.clone(), true, cx);
                                })),
                        ),
                    cx,
                )
            }
        };

        div()
            .id("author-modal-bg")
            .absolute()
            .inset_0()
            .bg(rgba(0x14151C78))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.active_modal = AuthorModal::None;
                cx.notify();
            }))
            .child(
                div()
                    .id("author-modal-guard")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(inner),
            )
            .into_any_element()
    }

    fn a_modal_shell(
        &self,
        title: impl Into<SharedString>,
        w: f32,
        body: Div,
        footer: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        div()
            .w(px(w))
            .max_h(px(780.))
            .rounded(px(12.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border_strong))
            .v_flex()
            .child(
                div()
                    .px(px(18.))
                    .py(px(12.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_semibold().text_sm().child(title.into()))
                    .child(
                        Button::new("am-x")
                            .xsmall()
                            .ghost()
                            .label("关闭 (Esc)")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = AuthorModal::None;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().p(px(18.)).child(body).overflow_y_scrollbar())
            .child(
                div()
                    .px(px(18.))
                    .py(px(10.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(footer),
            )
    }

    fn render_cmd_palette(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let q = self.cmd_search_input.read(cx).value().trim().to_lowercase();
        let mut items: Vec<(String, String, usize)> = Vec::new();
        for (i, n) in self.metro_nodes.iter().enumerate() {
            if q.is_empty() || n.label.to_lowercase().contains(&q) || n.id.to_lowercase().contains(&q) {
                items.push((format!("定位步骤 {:02} · {}", i + 1, n.label), n.id.clone(), i));
            }
        }
        let body = div()
            .v_flex()
            .gap(px(10.))
            .child(Input::new(&self.cmd_search_input).small())
            .child(div().v_flex().gap(px(4.)).children(
                items.into_iter().enumerate().map(|(k, (lbl, sub, step_idx))| {
                    div()
                        .id(SharedString::from(format!("cmd-it-{k}")))
                        .cursor_pointer()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(7.))
                        .bg(c(p.rail))
                        .h_flex()
                        .justify_between()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_step_idx = step_idx;
                            this.focus_canvas_on_step(step_idx);
                            this.load_selected_step_trial(cx);
                            this.active_modal = AuthorModal::None;
                            cx.notify();
                        }))
                        .child(div().text_xs().font_medium().child(lbl))
                        .child(div().text_xs().text_color(c(p.ink_muted)).child(sub))
                }),
            ));
        self.a_modal_shell("全局快捷命令面板 (Ctrl+K)", 560.0, body, div(), cx)
    }

    /// 节点内部解剖与策略微调弹层（对齐 WebView `author_inspector_impl.js`：子步骤解剖、旁路开关、本预设终点、执行模式与发给 AI 微调）
    fn render_step_inspector_modal(&self, step_idx: usize, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let Some(node) = self.metro_nodes.get(step_idx).cloned() else {
            return self.a_modal_shell("节点解剖", 680.0, div().child("未选中有效步骤"), div(), cx);
        };
        let meta = self
            .xray_json
            .as_ref()
            .and_then(|x| x["steps"].get(&node.id).or_else(|| x["slots"]["steps"].get(&node.id)))
            .cloned()
            .unwrap_or(Value::Null);
        let summary = meta["summary"].as_str().unwrap_or("").to_owned();
        let guidance = meta["vibe_guidance"].as_str().unwrap_or("").to_owned();
        let internal_flow = meta["internal_flow"].as_array().cloned().unwrap_or_default();
        let modes = meta["modes"].as_array().cloned().unwrap_or_default();

        let preset_val = self
            .presets
            .iter()
            .find(|pr| pr["id"].as_str() == Some(self.selected_preset_id.as_str()));
        let is_stop_after = preset_val.and_then(|pr| pr["stop_after"].as_str()) == Some(node.id.as_str());
        let is_bypassed = preset_val
            .and_then(|pr| pr["steps"][&node.id]["enabled"].as_bool())
            == Some(false);
        let cur_mode = preset_val
            .and_then(|pr| pr["steps"][&node.id]["mode"].as_str())
            .unwrap_or("")
            .to_owned();

        let sid_stop = node.id.clone();
        let sid_byp = node.id.clone();
        let sid_ai = node.id.clone();
        let slbl_ai = node.label.clone();

        let body = div()
            .v_flex()
            .gap(px(12.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_sm().font_bold().child(format!("{:02} {} ({})", step_idx + 1, node.label, node.id)))
                    .child(micro_badge(node.freedom.clone(), p.accent, p.accent_soft, p.accent_border)),
            )
            .when(!summary.is_empty(), |d| {
                d.child(div().text_xs().text_color(c(p.ink_secondary)).child(summary))
            })
            .when(!guidance.is_empty(), |d| {
                d.child(
                    div()
                        .p(px(10.))
                        .rounded(px(7.))
                        .bg(c(p.rail))
                        .border_l_2()
                        .border_color(c(p.accent))
                        .text_xs()
                        .text_color(c(p.ink_secondary))
                        .child(guidance),
                )
            })
            .child(
                div()
                    .p(px(12.))
                    .rounded(px(9.))
                    .bg(c(p.surface_soft))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(8.))
                    .child(div().text_xs().font_semibold().child("本预设节点级运行策略"))
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(
                                Button::new("ins-toggle-bypass")
                                    .xsmall()
                                    .ghost()
                                    .label(if is_bypassed { "⏭ 当前：旁路跳过（点此恢复执行）" } else { "✓ 当前：正常执行（点此旁路跳过）" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_step_bypass_in_preset(sid_byp.clone(), cx);
                                    })),
                            )
                            .child(
                                Button::new("ins-toggle-stop")
                                    .xsmall()
                                    .ghost()
                                    .label(if is_stop_after { "🏁 当前：本预设终点（点此取消）" } else { "设为本预设终点 (stop_after)" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_step_stop_after_in_preset(sid_stop.clone(), cx);
                                    })),
                            ),
                    )
                    .when(!modes.is_empty(), |d| {
                        let sid_m = node.id.clone();
                        d.child(div().h_flex().flex_wrap().gap(px(5.)).children(
                            modes.into_iter().enumerate().map(|(mi, m)| {
                                let mid = m["id"].as_str().or_else(|| m.as_str()).unwrap_or("").to_owned();
                                let mlbl = m["label"].as_str().unwrap_or(&mid).to_owned();
                                let act = mid == cur_mode;
                                let sid_c = sid_m.clone();
                                Button::new(SharedString::from(format!("ins-mode-{mi}")))
                                    .xsmall()
                                    .ghost()
                                    .label(if act { format!("✓ {mlbl}") } else { mlbl })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_step_mode_in_preset(sid_c.clone(), mid.clone(), cx);
                                    }))
                            }),
                        ))
                    }),
            )
            .when(!internal_flow.is_empty(), |d| {
                d.child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child(format!("内部微流程解剖（{} 个子环节）", internal_flow.len())))
                    .child(div().v_flex().gap(px(6.)).children(
                        internal_flow.into_iter().enumerate().map(|(si, sub)| {
                            let stitle = sub["label"].as_str().or_else(|| sub["title"].as_str()).or_else(|| sub["id"].as_str()).unwrap_or("子环节").to_owned();
                            let sdesc = sub["description"].as_str().or_else(|| sub["summary"].as_str()).unwrap_or("").to_owned();
                            let skind = sub["kind"].as_str().unwrap_or("substep").to_owned();
                            div()
                                .p(px(9.))
                                .rounded(px(8.))
                                .bg(c(p.rail))
                                .border_1()
                                .border_color(c(p.border))
                                .v_flex()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .h_flex()
                                        .justify_between()
                                        .child(div().text_xs().font_semibold().child(format!("{}. {stitle}", si + 1)))
                                        .child(micro_badge(skind, p.ink_secondary, p.surface, p.border)),
                                )
                                .when(!sdesc.is_empty(), |x| {
                                    x.child(div().text_xs().text_color(c(p.ink_muted)).child(sdesc))
                                })
                        }),
                    ))
            })
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(9.))
                    .bg(c(p.surface_soft))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(7.))
                    .child(
                        div()
                            .id("ins-adv-slot-toggle")
                            .cursor_pointer()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.inspector_advanced_slot_open = !this.inspector_advanced_slot_open;
                                cx.notify();
                            }))
                            .child(div().text_xs().font_semibold().text_color(c(p.ink_secondary)).child("⚙ 高级开发者选项：直接写回插槽定义 JSON（author_slot_upsert）"))
                            .child(div().text_xs().text_color(c(p.accent)).child(if self.inspector_advanced_slot_open { "收起 ▴" } else { "展开编辑 ▾" })),
                    )
                    .when(self.inspector_advanced_slot_open, |d| {
                        d.child(
                            div()
                                .h_flex()
                                .gap(px(6.))
                                .child(div().flex_1().child(Input::new(&self.slot_upsert_id_input).small()))
                                .child(div().flex_1().child(Input::new(&self.slot_upsert_item_input).small())),
                        )
                        .child(Editor::new(&self.slot_upsert_editor).h(px(110.)).bordered(true))
                        .child(
                            div().h_flex().justify_end().child(
                                Button::new("ins-upsert-slot")
                                    .xsmall()
                                    .primary()
                                    .label("写入插槽 JSON")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.upsert_slot_definition(cx);
                                    })),
                            ),
                        )
                    }),
            );

        let footer = div()
            .h_flex()
            .gap(px(8.))
            .child(
                Button::new("ins-compile-preview")
                    .small()
                    .ghost()
                    .label("编译预览")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.compile_preview_current_preset(cx);
                    })),
            )
            .child(
                Button::new("ins-ask-ai")
                    .small()
                    .ghost()
                    .label("🎯 带此节点解剖去让 AI 改")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_modal = AuthorModal::None;
                        this.pick_target_for_ai(
                            format!("步骤解剖 · {slbl_ai} ({sid_ai})"),
                            json!({"kind": "step_inspector", "step_id": sid_ai}),
                            cx,
                        );
                    })),
            )
            .child(
                Button::new("ins-save-pre")
                    .small()
                    .primary()
                    .label("保存预设变更")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.save_current_preset(cx);
                    })),
            );

        self.a_modal_shell("节点内部解剖与运行策略", 740.0, body, footer, cx)
    }

    fn render_card_preset_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let working_snapshot = self.current_working_preset_snapshot();
        let saved_current = self.current_preset_value().cloned();
        let unsaved_diff = if self.dirty_preset {
            saved_current
                .as_ref()
                .map(|saved| compute_preset_human_diff(saved, &working_snapshot, self.xray_json.as_ref()))
        } else {
            None
        };

        let body = div()
            .v_flex()
            .gap(px(14.))
            .child(
                div()
                    .h_flex()
                    .justify_between()
                    .child(div().text_xs().font_semibold().child("切换或删除卡带项目"))
                    .child(
                        Button::new("cp-new-card")
                            .xsmall()
                            .primary()
                            .label("+ 新建卡带脚手架")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = AuthorModal::NewCard;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().v_flex().gap(px(6.)).children(
                self.catalog_cards.iter().enumerate().map(|(i, card)| {
                    let cid = card["id"].as_str().unwrap_or("").to_owned();
                    let title = card["title"].as_str().unwrap_or(&cid).to_owned();
                    let act = cid == self.selected_card_id;
                    let cid_c = cid.clone();
                    let cid_del = cid.clone();
                    let title_del = title.clone();
                    div()
                        .p(px(8.))
                        .rounded(px(8.))
                        .bg(c(if act { p.accent_soft } else { p.rail }))
                        .border_1()
                        .border_color(c(if act { p.accent } else { p.border }))
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .id(SharedString::from(format!("cp-card-{i}")))
                                .flex_1()
                                .cursor_pointer()
                                .text_xs()
                                .font_semibold()
                                .text_color(c(if act { p.accent } else { p.ink }))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.load_card(&cid_c, window, cx);
                                    this.active_modal = AuthorModal::None;
                                }))
                                .child(format!("{title} ({cid})")),
                        )
                        .child(
                            Button::new(SharedString::from(format!("cp-card-del-{i}")))
                                .xsmall()
                                .ghost()
                                .label("删除")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.active_modal = AuthorModal::ConfirmDeleteCard {
                                        card_id: cid_del.clone(),
                                        title: title_del.clone(),
                                    };
                                    cx.notify();
                                })),
                        )
                }),
            ))
            .when_some(unsaved_diff, |d, udiff| {
                let mut all_lines: Vec<String> = Vec::new();
                all_lines.extend(udiff.input_changes.iter().cloned());
                all_lines.extend(udiff.bypass_changes.iter().cloned());
                all_lines.extend(udiff.pause_changes.iter().cloned());
                all_lines.extend(udiff.strategy_changes.iter().cloned());
                d.child(
                    div()
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(c(p.warn_soft))
                        .border_1()
                        .border_color(c(p.warn_border))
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
                                        .text_xs()
                                        .font_bold()
                                        .text_color(c(p.warn))
                                        .child(icon_label(
                                            "file-diff",
                                            13.0,
                                            p.warn,
                                            format!("当前未保存改动：{}", udiff.one_liner),
                                            5.0,
                                        )),
                                )
                                .child(
                                    Button::new("cp-save-dirty-now")
                                        .xsmall()
                                        .primary()
                                        .label("立即保存*")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.save_current_preset(cx);
                                        })),
                                ),
                        )
                        .children(all_lines.into_iter().take(6).map(|line| {
                            div()
                                .text_xs()
                                .text_color(c(p.ink_secondary))
                                .child(format!("• {line}"))
                        })),
                )
            })
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().font_semibold().child("切换当前卡带场景预设（自带人类可读 Diff 对照）"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ink_muted))
                            .child("切预设前一眼看清改了哪些插槽、旁路与停顿口"),
                    ),
            )
            .child(div().v_flex().gap(px(6.)).children(
                self.presets.iter().enumerate().map(|(i, pr)| {
                    let pid = pr["id"].as_str().unwrap_or("").to_owned();
                    let name = pr["name"].as_str().unwrap_or(&pid).to_owned();
                    let is_def = pr["is_default"].as_bool().unwrap_or(false);
                    let act = pid == self.selected_preset_id;
                    let diff_vs_cur = if !act {
                        Some(compute_preset_human_diff(&working_snapshot, pr, self.xray_json.as_ref()))
                    } else {
                        None
                    };
                    let is_diff_expanded = self.preset_diff_inspect_id.as_deref() == Some(pid.as_str());
                    let pid_s = pid.clone();
                    let pid_d = pid.clone();
                    let pid_diff = pid.clone();
                    let pr_def = pr.clone();
                    div()
                        .p(px(9.))
                        .rounded(px(8.))
                        .bg(c(if act { p.accent_soft } else { p.rail }))
                        .border_1()
                        .border_color(c(if act { p.accent_border } else { p.border }))
                        .v_flex()
                        .gap(px(5.))
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("cp-pr-{i}")))
                                        .flex_1()
                                        .min_w_0()
                                        .cursor_pointer()
                                        .v_flex()
                                        .gap(px(2.))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.selected_preset_id = pid_s.clone();
                                            this.apply_selected_preset_inputs(window, cx);
                                            this.rebuild_metro_topology();
                                            this.dirty_preset = false;
                                            this.preset_diff_inspect_id = None;
                                            this.active_modal = AuthorModal::None;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(c(if act { p.accent } else { p.ink }))
                                                .child(format!(
                                                    "{name} ({pid}){}{}",
                                                    if is_def { " ★默认" } else { "" },
                                                    if act { " · 当前使用中" } else { "" }
                                                )),
                                        )
                                        .when_some(diff_vs_cur.as_ref(), |d, df| {
                                            d.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(c(p.ink_muted))
                                                    .child(format!("相比当前：{}", df.one_liner)),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .h_flex()
                                        .gap(px(4.))
                                        .when(!act, |x| {
                                            x.child(
                                                Button::new(SharedString::from(format!("cp-pr-diff-{i}")))
                                                    .xsmall()
                                                    .ghost()
                                                    .label(if is_diff_expanded { "收起差异" } else { "对照明细" })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if this.preset_diff_inspect_id.as_deref()
                                                            == Some(pid_diff.as_str())
                                                        {
                                                            this.preset_diff_inspect_id = None;
                                                        } else {
                                                            this.preset_diff_inspect_id =
                                                                Some(pid_diff.clone());
                                                        }
                                                        cx.notify();
                                                    })),
                                            )
                                        })
                                        .when(!is_def, |x| {
                                            x.child(
                                                Button::new(SharedString::from(format!("cp-pr-def-{i}")))
                                                    .xsmall()
                                                    .ghost()
                                                    .label("设为默认")
                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                        this.set_default_preset(pr_def.clone(), window, cx);
                                                    })),
                                            )
                                        })
                                        .child(
                                            Button::new(SharedString::from(format!("cp-pr-del-{i}")))
                                                .xsmall()
                                                .ghost()
                                                .label("删除")
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.delete_preset_by_id(pid_d.clone(), window, cx);
                                                })),
                                        ),
                                ),
                        )
                        .when(is_diff_expanded, |d| {
                            if let Some(df) = diff_vs_cur {
                                let mut details: Vec<(&'static str, &str, Vec<String>)> = Vec::new();
                                if !df.input_changes.is_empty() {
                                    details.push(("plug", "插槽变更", df.input_changes));
                                }
                                if !df.bypass_changes.is_empty() {
                                    details.push(("skip-forward", "旁路 / 启停", df.bypass_changes));
                                }
                                if !df.pause_changes.is_empty() {
                                    details.push(("hand", "停顿口变化", df.pause_changes));
                                }
                                if !df.strategy_changes.is_empty() {
                                    details.push(("flag", "策略 / 终点", df.strategy_changes));
                                }
                                d.child(
                                    div()
                                        .p(px(8.))
                                        .rounded(px(6.))
                                        .bg(c(p.surface))
                                        .border_1()
                                        .border_color(c(p.border))
                                        .v_flex()
                                        .gap(px(4.))
                                        .when(details.is_empty(), |box_d| {
                                            box_d.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(c(p.ink_muted))
                                                    .child("该预设与当前生效配置完全一致。"),
                                            )
                                        })
                                        .children(details.into_iter().map(|(ic, heading, items)| {
                                            div()
                                                .v_flex()
                                                .gap(px(2.))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(c(p.ink))
                                                        .child(icon_label(ic, 11.5, p.accent, heading, 4.0)),
                                                )
                                                .children(items.into_iter().map(|it| {
                                                    div()
                                                        .text_xs()
                                                        .text_color(c(p.ink_secondary))
                                                        .child(format!("  • {it}"))
                                                }))
                                        })),
                                )
                            } else {
                                d
                            }
                        })
                }),
            ))
            .child(
                div()
                    .h_flex()
                    .gap(px(6.))
                    .child(div().flex_1().child(Input::new(&self.new_preset_name_input).small()))
                    .child(
                        Button::new("cp-compile-preset")
                            .small()
                            .ghost()
                            .label("编译预览")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.compile_preview_current_preset(cx);
                            })),
                    )
                    .child(
                        Button::new("cp-new-preset")
                            .small()
                            .primary()
                            .label("克隆当前策略为新预设")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clone_current_as_new_preset(window, cx);
                            })),
                    ),
            );

        self.a_modal_shell("卡带项目与场景预设管理", 760.0, body, div(), cx)
    }

    fn render_delete_card_confirm_modal(&self, card_id: String, title: String, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let cid_go = card_id.clone();
        let body = div()
            .v_flex()
            .gap(px(10.))
            .child(div().text_sm().font_bold().text_color(c(p.err)).child(format!("确认永久删除卡带「{title}」？")))
            .child(div().text_xs().text_color(c(p.ink_secondary)).child(format!("将调用 author_card_delete 清理 `{card_id}` 的工作区目录与关联代理会话，此操作不可撤销。")));
        let footer = div()
            .h_flex()
            .gap(px(8.))
            .child(
                Button::new("del-card-cancel")
                    .small()
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_modal = AuthorModal::CardPresetMenu;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("del-card-ok")
                    .small()
                    .danger()
                    .label("确认永久删除卡带")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.delete_card_confirmed(cid_go.clone(), window, cx);
                    })),
            );
        self.a_modal_shell("删除卡带二次确认", 520.0, body, footer, cx)
    }

    fn render_deploy_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let valid_ok = self
            .validate_report
            .as_ref()
            .and_then(|v| v["valid"].as_bool())
            .unwrap_or(false);
        let val_badge = if valid_ok {
            let dg = self
                .validate_report
                .as_ref()
                .and_then(|v| v["digest"].as_str())
                .unwrap_or("");
            let short_dg: String = dg.chars().take(24).collect();
            micro_badge(format!("✓ 校验通过 · {short_dg}"), p.ok, p.ok_soft, p.ok_border)
        } else {
            let em = self
                .validate_report
                .as_ref()
                .and_then(|v| v["error"]["message"].as_str().or_else(|| v["error"].as_str()))
                .unwrap_or("待校验");
            micro_badge(format!("⚠ {em}"), p.err, p.err_soft, p.err_border)
        };
        let val_pretty = self
            .validate_report
            .as_ref()
            .and_then(|v| serde_json::to_string_pretty(v).ok())
            .unwrap_or_else(|| "校验就绪".into());
        let dep_pretty = self
            .deploy_report
            .as_ref()
            .and_then(|v| serde_json::to_string_pretty(v).ok());

        let body = div()
            .v_flex()
            .gap(px(12.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().font_semibold().child("草稿契约校验结果"))
                    .child(val_badge),
            )
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(c(p.rail))
                    .child(selectable_code_block("dep-val-json", "json", &val_pretty)),
            )
            .when_some(dep_pretty, |d, dp| {
                d.child(div().text_xs().font_semibold().text_color(c(p.ok)).child("部署 / 导出回执"))
                    .child(
                        div()
                            .p(px(10.))
                            .rounded(px(8.))
                            .bg(c(p.ok_soft))
                            .child(selectable_code_block("dep-res-json", "json", &dp)),
                    )
            });

        let footer = div()
            .h_flex()
            .gap(px(8.))
            .child(
                Button::new("dep-enterprise-audit")
                    .small()
                    .ghost()
                    .label("🛡 部署前整链企业体检")
                    .on_click(cx.listener(|this, _, _, cx| this.open_card_enterprise_audit(cx))),
            )
            .child(
                Button::new("dep-export")
                    .small()
                    .ghost()
                    .label("导出便携分享包")
                    .on_click(cx.listener(|this, _, _, cx| this.execute_export_package(cx))),
            )
            .child(
                Button::new("dep-push")
                    .small()
                    .primary()
                    .label("一键部署到客户运行台")
                    .on_click(cx.listener(|this, _, _, cx| this.execute_deploy_to_runtime(cx))),
            );

        self.a_modal_shell("校验、部署与分享", 700.0, body, footer, cx)
    }

    fn render_card_enterprise_audit_modal(
        &self,
        loading: bool,
        report: Option<CardEnterpriseAuditReport>,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let Some(rep) = report else {
            let body = div()
                .p(px(28.))
                .v_flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(c(p.ink))
                        .child(if loading {
                            "🛡 正在扫描全链各步真实源码并生成企业规范体检单…"
                        } else {
                            "暂无体检报告"
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c(p.ink_muted))
                        .child("扫描内容：硬编码密钥红线、显式外部副作用、本机路径/跨机越界、确定性锁死占比与输出契约覆盖。"),
                );
            return self.a_modal_shell("卡带整链企业规范体检单", 960.0, body, div(), cx);
        };

        let (g_fg, g_bg, g_bd) = match rep.grade_level.as_str() {
            "err" => (p.err, p.err_soft, p.err_border),
            "warn" => (p.warn, p.warn_soft, p.warn_border),
            _ => (p.ok, p.ok_soft, p.ok_border),
        };
        let lock_pct = if rep.total_steps > 0 {
            (rep.locked_count * 100) / rep.total_steps
        } else {
            0
        };
        let md_report = format_card_audit_markdown(&rep);
        let md_copy = md_report.clone();
        let has_issues = rep.secret_risk_steps > 0 || rep.boundary_warn_steps > 0;
        let ai_prompt = format!(
            "请根据以下卡带整链企业规范体检单，逐项整改所有密钥红线、跨机路径越界与待补齐的输出契约，保持 FBP 房间边界与确定性锁死原则：\n\n{md_report}"
        );

        let body = div()
            .v_flex()
            .gap(px(12.))
            // 1. 综合结论横幅
            .child(
                div()
                    .p(px(12.))
                    .rounded(px(9.))
                    .bg(c(g_bg))
                    .border_1()
                    .border_color(c(g_bd))
                    .v_flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_sm()
                            .font_bold()
                            .text_color(c(g_fg))
                            .child(icon_label(
                                if rep.grade_level == "err" || rep.grade_level == "warn" {
                                    "shield-alert"
                                } else {
                                    "shield-check"
                                },
                                15.0,
                                g_fg,
                                rep.overall_grade.clone(),
                                6.0,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .children(rep.unique_side_effects.iter().map(|ef| {
                                micro_badge(ef.clone(), p.ink_secondary, p.surface, p.border)
                            })),
                    ),
            )
            // 2. 四项核心治理指标卡
            .child(
                div()
                    .h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .p(px(10.))
                            .rounded(px(8.))
                            .bg(c(p.surface_soft))
                            .border_1()
                            .border_color(c(p.border))
                            .v_flex()
                            .gap(px(3.))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("确定性锁死占比"))
                            .child(
                                div()
                                    .text_sm()
                                    .font_bold()
                                    .text_color(c(p.ok))
                                    .child(format!(
                                        "{}/{} 步 ({lock_pct}%)",
                                        rep.locked_count, rep.total_steps
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_muted))
                                    .child(format!("插槽 {} · 策略 {}", rep.slot_count, rep.vibe_count)),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .p(px(10.))
                            .rounded(px(8.))
                            .bg(c(if rep.secret_risk_steps > 0 { p.err_soft } else { p.surface_soft }))
                            .border_1()
                            .border_color(c(if rep.secret_risk_steps > 0 { p.err_border } else { p.border }))
                            .v_flex()
                            .gap(px(3.))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("密钥零硬编码红线"))
                            .child(
                                div()
                                    .text_sm()
                                    .font_bold()
                                    .text_color(c(if rep.secret_risk_steps > 0 { p.err } else { p.ok }))
                                    .child(if rep.secret_risk_steps == 0 {
                                        "✓ 0 处风险".into()
                                    } else {
                                        format!("⛔ {} 步告警", rep.secret_risk_steps)
                                    }),
                            )
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("环境变量读取自动放行")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .p(px(10.))
                            .rounded(px(8.))
                            .bg(c(if rep.boundary_warn_steps > 0 { p.warn_soft } else { p.surface_soft }))
                            .border_1()
                            .border_color(c(if rep.boundary_warn_steps > 0 { p.warn_border } else { p.border }))
                            .v_flex()
                            .gap(px(3.))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("跨机路径与 FBP 边界"))
                            .child(
                                div()
                                    .text_sm()
                                    .font_bold()
                                    .text_color(c(if rep.boundary_warn_steps > 0 { p.warn } else { p.ok }))
                                    .child(if rep.boundary_warn_steps == 0 {
                                        "✓ 0 处越界".into()
                                    } else {
                                        format!("⚠ {} 步提示", rep.boundary_warn_steps)
                                    }),
                            )
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("防止硬编码本机路径")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .p(px(10.))
                            .rounded(px(8.))
                            .bg(c(p.surface_soft))
                            .border_1()
                            .border_color(c(p.border))
                            .v_flex()
                            .gap(px(3.))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("输出契约覆盖"))
                            .child(
                                div()
                                    .text_sm()
                                    .font_bold()
                                    .text_color(c(p.accent))
                                    .child(format!(
                                        "{}/{} 步",
                                        rep.contract_covered_steps, rep.total_steps
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_muted))
                                    .child(format!("已扫源码 {}/{} 步", rep.scanned_steps, rep.total_steps)),
                            ),
                    ),
            )
            // 3. 逐步骤治理清单（每行可直达该步源码审阅器）
            .child(
                div()
                    .v_flex()
                    .gap(px(6.))
                    .children(rep.rows.into_iter().map(|r| {
                        let sidx = r.step_idx;
                        let (f_lbl, f_fg, f_bg, f_bd) = match r.freedom.as_str() {
                            "slot" => ("有界插槽", p.accent, p.accent_soft, p.accent_border),
                            "vibe" => ("精炼策略", p.warn, p.warn_soft, p.warn_border),
                            _ => ("确定性锁死", p.ok, p.ok_soft, p.ok_border),
                        };
                        let (st_txt, st_fg, st_bg, st_bd, effs, hits, bnotes) =
                            if let Some(a) = r.audit {
                                let (fg, bg, bd) = if a.has_secret_risk {
                                    (p.err, p.err_soft, p.err_border)
                                } else if !a.boundary_ok {
                                    (p.warn, p.warn_soft, p.warn_border)
                                } else {
                                    (p.ok, p.ok_soft, p.ok_border)
                                };
                                (
                                    a.compliance_label,
                                    fg,
                                    bg,
                                    bd,
                                    a.side_effects,
                                    a.secret_hits,
                                    a.boundary_notes,
                                )
                            } else {
                                (
                                    r.read_error.unwrap_or_else(|| "未读取源码".into()),
                                    p.warn,
                                    p.warn_soft,
                                    p.warn_border,
                                    Vec::new(),
                                    Vec::new(),
                                    Vec::new(),
                                )
                            };
                        div()
                            .p(px(9.))
                            .rounded(px(8.))
                            .bg(c(p.surface_soft))
                            .border_1()
                            .border_color(c(p.border))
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
                                            .h_flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_bold()
                                                    .text_color(c(p.ink))
                                                    .child(format!("{:02} {}", sidx + 1, r.label)),
                                            )
                                            .child(micro_badge(f_lbl, f_fg, f_bg, f_bd))
                                            .child(micro_badge(st_txt, st_fg, st_bg, st_bd))
                                            .child(micro_icon_badge(
                                                if r.has_output_contract { "circle-check" } else { "triangle-alert" },
                                                if r.has_output_contract { "契约已声明" } else { "缺输出契约" },
                                                if r.has_output_contract { p.ok } else { p.ink_muted },
                                                p.surface,
                                                p.border,
                                            )),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("audit-open-code-{sidx}")))
                                            .xsmall()
                                            .ghost()
                                            .label("审阅源码 ↗")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.selected_step_idx = sidx;
                                                this.open_selected_step_code(cx);
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c(p.ink_muted))
                                            .child(format!("{} · {} 个插槽", r.code_path, r.slot_count)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(4.))
                                            .children(effs.into_iter().map(|ef| {
                                                micro_badge(ef, p.ink_secondary, p.surface, p.border)
                                            })),
                                    ),
                            )
                            .children(hits.into_iter().map(|h| {
                                div().text_xs().font_semibold().text_color(c(p.err)).child(format!("⛔ {h}"))
                            }))
                            .children(bnotes.into_iter().map(|b| {
                                div().text_xs().text_color(c(p.warn)).child(format!("⚠ {b}"))
                            }))
                    })),
            );

        let footer = div()
            .h_flex()
            .items_center()
            .gap(px(8.))
            .child(
                Button::new("audit-rescan")
                    .small()
                    .ghost()
                    .label("🔄 重新扫描")
                    .on_click(cx.listener(|this, _, _, cx| this.open_card_enterprise_audit(cx))),
            )
            .child(
                Button::new("audit-copy-md")
                    .small()
                    .ghost()
                    .label("📋 复制 Markdown 体检单")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_text(md_copy.clone(), "整链企业规范体检单", cx);
                    })),
            )
            .child(
                Button::new("audit-ask-ai")
                    .small()
                    .primary()
                    .label(if has_issues {
                        "🎯 让 AI 批量整改告警项"
                    } else {
                        "🎯 让 AI 做深度企业规范复核"
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.active_modal = AuthorModal::None;
                        this.prefs.author_agent_open = true;
                        this.save_prefs();
                        this.send_agent_prompt(Some(ai_prompt.clone()), window, cx);
                    })),
            );

        self.a_modal_shell(
            format!("整链企业规范体检单 · {}", rep.card_title),
            980.0,
            body,
            footer,
            cx,
        )
    }

    fn render_new_card_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let body = div()
            .v_flex()
            .gap(px(10.))
            .child(div().text_xs().text_color(c(p.ink_muted)).child("新卡带名称"))
            .child(Input::new(&self.new_card_title_input).small())
            .child(div().text_xs().text_color(c(p.ink_muted)).child("一句话目标说明（建完自动打开 AI 协助生成真实业务步骤）"))
            .child(Input::new(&self.new_card_goal_input).small());
        let footer = div().child(
            Button::new("nc-create")
                .small()
                .primary()
                .label("生成卡带脚手架")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.scaffold_new_card(window, cx);
                })),
        );
        self.a_modal_shell("新建卡带脚手架", 560.0, body, footer, cx)
    }

    fn render_docs_vault_modal(&self, vault_id: String, title: String, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let active_rel = self
            .docs_vault_content
            .as_ref()
            .map(|(r, _)| r.as_str())
            .unwrap_or("");
        let doc_q = self.docs_search_input.read(cx).value().trim().to_lowercase();
        let filtered: Vec<Value> = self
            .docs_vault_files
            .iter()
            .filter(|f| {
                if doc_q.is_empty() {
                    return true;
                }
                let rel = f["rel_path"].as_str().or_else(|| f["path"].as_str()).unwrap_or("");
                let ft = f["title"].as_str().unwrap_or("");
                rel.to_lowercase().contains(&doc_q) || ft.to_lowercase().contains(&doc_q)
            })
            .cloned()
            .collect();

        let (preview_el, copy_body, rel_for_ai): (AnyElement, String, String) =
            if let Some((ref rel, ref content)) = self.docs_vault_content {
                let is_json = rel.to_ascii_lowercase().ends_with(".json");
                let el = if self.docs_raw_mode {
                    selectable_code_block("dv-raw", if is_json { "json" } else { "text" }, content)
                } else if is_json {
                    let pretty = serde_json::from_str::<Value>(content)
                        .ok()
                        .and_then(|v| serde_json::to_string_pretty(&v).ok())
                        .unwrap_or_else(|| content.clone());
                    selectable_code_block("dv-json", "json", &pretty)
                } else {
                    selectable_markdown("dv-md", content.clone())
                };
                (el, content.clone(), rel.clone())
            } else {
                (
                    div().text_xs().text_color(c(p.ink_muted)).child("点击左侧文档预览全文").into_any_element(),
                    String::new(),
                    String::new(),
                )
            };

        let body = div()
            .h_flex()
            .gap(px(12.))
            .h(px(540.))
            .child(
                div()
                    .w(px(260.))
                    .h_full()
                    .v_flex()
                    .gap(px(6.))
                    .child(Input::new(&self.docs_search_input).small())
                    .when(filtered.is_empty(), |d| {
                        d.child(div().text_xs().text_color(c(p.ink_muted)).child("仓内暂无匹配文档"))
                    })
                    .children(filtered.into_iter().enumerate().map(|(i, f)| {
                        let rel = f["rel_path"].as_str().or_else(|| f["path"].as_str()).unwrap_or("").to_owned();
                        let ftitle = f["title"].as_str().filter(|s| !s.is_empty()).unwrap_or(&rel).to_owned();
                        let act = rel == active_rel;
                        let rel_c = rel.clone();
                        let vid_c = vault_id.clone();
                        div()
                            .id(SharedString::from(format!("dv-f-{i}")))
                            .cursor_pointer()
                            .p(px(8.))
                            .rounded(px(7.))
                            .bg(c(if act { p.accent_soft } else { p.rail }))
                            .border_1()
                            .border_color(c(if act { p.accent_border } else { p.border }))
                            .v_flex()
                            .gap(px(2.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.read_docs_vault_file(vid_c.clone(), rel_c.clone(), cx);
                            }))
                            .child(div().text_xs().font_semibold().text_color(c(if act { p.accent } else { p.ink })).child(ftitle))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child(rel))
                    }))
                    .overflow_y_scrollbar(),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .p(px(14.))
                    .rounded(px(8.))
                    .bg(c(p.rail))
                    .border_1()
                    .border_color(c(p.border))
                    .child(preview_el)
                    .overflow_y_scrollbar(),
            );

        let vid_ai = vault_id.clone();
        let footer = div()
            .h_flex()
            .gap(px(8.))
            .child(
                Button::new("dv-raw-toggle")
                    .small()
                    .ghost()
                    .label(if self.docs_raw_mode { "Markdown 富文本" } else { "原始文本" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.docs_raw_mode = !this.docs_raw_mode;
                        cx.notify();
                    })),
            )
            .when(!copy_body.is_empty(), |d| {
                d.child(
                    Button::new("dv-copy-btn")
                        .small()
                        .ghost()
                        .label("复制全文")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_text(copy_body.clone(), "文档仓内容", cx);
                        })),
                )
            })
            .when(!rel_for_ai.is_empty(), |d| {
                d.child(
                    Button::new("dv-ask-ai")
                        .small()
                        .primary()
                        .label("🎯 让 AI 改这份文档")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.active_modal = AuthorModal::None;
                            this.pick_target_for_ai(
                                format!("文档仓 · {rel_for_ai}"),
                                json!({"kind": "docs_vault_file", "vault_id": vid_ai, "rel_path": rel_for_ai}),
                                cx,
                            );
                        })),
                )
            });

        self.a_modal_shell(format!("文档仓 · {title}"), 920.0, body, footer, cx)
    }

    /// 升级版 SQLite 数据仓弹窗：支持检索、立即抓新料并自动刷新、置顶/正常/忽略策展（`author_datastore_mutate` `set_flag`）与多行 JSON 语法高亮 `sources.json` 编排保存（切仓彻底清空防串值）！
    fn render_datastore_modal(&mut self, vault_id: String, title: String, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let vid_q = vault_id.clone();
        let vid_f = vault_id.clone();
        let vid_s = vault_id.clone();
        if self.ds_sources_dirty_sync {
            let sync_text = self.ds_sources_cache.clone();
            self.ds_sources_editor.update(cx, |s, cx| {
                s.set_value(sync_text, window, cx);
            });
            self.ds_sources_dirty_sync = false;
        }
        let mut body = div()
            .v_flex()
            .gap(px(10.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div().h_flex().gap(px(4.)).children(
                            [(false, "数据库记录与策展"), (true, "信源配置 (sources.json)")].into_iter().map(|(is_src, lbl)| {
                                let act = self.ds_sources_tab == is_src;
                                div()
                                    .id(SharedString::from(format!("ds-tab-{is_src}")))
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded(px(6.))
                                    .bg(c(if act { p.accent_soft } else { p.recess }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else { p.border }))
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.ds_sources_tab = is_src;
                                        if is_src {
                                            let cached = this.ds_sources_cache.clone();
                                            this.ds_sources_editor.update(cx, |s, cx| {
                                                if s.value().trim().is_empty() {
                                                    s.set_value(cached, window, cx);
                                                }
                                            });
                                        }
                                        cx.notify();
                                    }))
                                    .child(lbl)
                            }),
                        ),
                    )
                    .child(
                        Button::new("ds-fetch-now")
                            .xsmall()
                            .primary()
                            .label("⚡ 立即抓新料")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.fetch_datastore_now(vid_f.clone(), cx);
                            })),
                    ),
            );

        if self.ds_sources_tab {
            body = body
                .child(div().text_xs().text_color(c(p.ink_muted)).child(format!("正在编辑数据仓 `{vault_id}` 的多行 sources.json（JSON 语法高亮与行号），保存后原子写回：")))
                .child(Editor::new(&self.ds_sources_editor).h(px(300.)).bordered(true))
                .child(
                    div()
                        .h_flex()
                        .justify_between()
                        .child(
                            Button::new("ds-reset-src")
                                .small()
                                .ghost()
                                .label("重置为当前仓已保存配置")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let cached = this.ds_sources_cache.clone();
                                    this.ds_sources_editor.update(cx, |s, cx| {
                                        s.set_value(cached, window, cx);
                                    });
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("ds-save-src")
                                .small()
                                .primary()
                                .label("保存信源配置")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.save_datastore_sources(vid_s.clone(), cx);
                                })),
                        ),
                );
        } else {
            body = body
                .child(
                    div()
                        .h_flex()
                        .gap(px(6.))
                        .child(div().flex_1().child(Input::new(&self.ds_search_input).small()))
                        .child(
                            Button::new("ds-search-btn")
                                .small()
                                .primary()
                                .label("检索")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.query_datastore_rows(vid_q.clone(), cx);
                                })),
                        ),
                )
                .when(self.datastore_rows.is_empty(), |d| {
                    d.child(div().text_xs().text_color(c(p.ink_muted)).child("当前数据仓暂无匹配记录"))
                })
                .children(self.datastore_rows.iter().take(50).enumerate().map(|(ri, r)| {
                    let item_id = r["id"].clone();
                    let cluster_id = r["cluster_id"].as_str().unwrap_or("").to_owned();
                    let flag = r["editorial_flag"].as_str().unwrap_or("normal").to_owned();
                    let t = r["zh_title"]
                        .as_str()
                        .or_else(|| r["title"].as_str())
                        .or_else(|| r["headline"].as_str())
                        .or_else(|| r["name"].as_str())
                        .or_else(|| r["kernel_id"].as_str())
                        .unwrap_or("数据记录")
                        .to_owned();
                    let sub = r["summary"]
                        .as_str()
                        .or_else(|| r["key_takeaway"].as_str())
                        .or_else(|| r["source"].as_str())
                        .unwrap_or("")
                        .chars()
                        .take(150)
                        .collect::<String>();
                    let vid_p = vault_id.clone();
                    let vid_n = vault_id.clone();
                    let vid_i = vault_id.clone();
                    let id_p = item_id.clone();
                    let id_n = item_id.clone();
                    let id_i = item_id;
                    let cl_p = cluster_id.clone();
                    let cl_n = cluster_id.clone();
                    let cl_i = cluster_id;
                    div()
                        .p(px(9.))
                        .rounded(px(7.))
                        .bg(c(p.rail))
                        .border_1()
                        .border_color(c(p.border))
                        .v_flex()
                        .gap(px(4.))
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(div().flex_1().min_w_0().text_xs().font_semibold().text_color(c(p.ink)).child(t))
                                .child(micro_badge(flag, p.ink_secondary, p.surface, p.border)),
                        )
                        .when(!sub.is_empty(), |x| {
                            x.child(div().text_xs().text_color(c(p.ink_muted)).child(sub))
                        })
                        .child(
                            div()
                                .h_flex()
                                .gap(px(4.))
                                .child(
                                    Button::new(SharedString::from(format!("ds-pin-{ri}")))
                                        .xsmall()
                                        .ghost()
                                        .label("📌 置顶必讲")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.mutate_datastore_flag(vid_p.clone(), id_p.clone(), cl_p.clone(), "pinned", cx);
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("ds-nrm-{ri}")))
                                        .xsmall()
                                        .ghost()
                                        .label("正常")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.mutate_datastore_flag(vid_n.clone(), id_n.clone(), cl_n.clone(), "normal", cx);
                                        })),
                                )
                                .child(
                                    Button::new(SharedString::from(format!("ds-ign-{ri}")))
                                        .xsmall()
                                        .ghost()
                                        .label("忽略")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.mutate_datastore_flag(vid_i.clone(), id_i.clone(), cl_i.clone(), "ignored", cx);
                                        })),
                                ),
                        )
                }));
        }
        self.a_modal_shell(format!("数据仓 · {title}（共 {} 条）", self.datastore_rows.len()), 880.0, body, div(), cx)
    }

    /// 升级版共享媒体资产仓弹窗：真实图片缩略图、分类/仅看已锁定筛选、原生上传（`author_media_vault_save`）、锁定切换与删除（`author_media_vault_mutate`）！
    fn render_media_vault_modal(&self, vault_id: String, title: String, cx: &mut Context<Self>) -> Div {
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
            .v_flex()
            .gap(px(10.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div().h_flex().gap(px(5.)).children(
                            [("all", "全部"), ("character", "角色"), ("scene", "场景"), ("prop", "道具")].into_iter().map(|(cat, lbl)| {
                                let act = self.media_cat_filter == cat;
                                div()
                                    .id(SharedString::from(format!("mv-cat-{cat}")))
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(6.))
                                    .bg(c(if act { p.accent_soft } else { p.recess }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else { p.border }))
                                    .text_xs()
                                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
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
                            .gap(px(6.))
                            .child(
                                Button::new("mv-lock-only")
                                    .xsmall()
                                    .ghost()
                                    .label(if self.media_locked_only { "☑ 仅看已锁定" } else { "☐ 仅看已锁定" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.media_locked_only = !this.media_locked_only;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("mv-upload-btn")
                                    .small()
                                    .primary()
                                    .label("+ 上传本地素材")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.upload_media_vault_from_disk(vid_up.clone(), cx);
                                    })),
                            ),
                    ),
            )
            .when(filtered.is_empty(), |d| {
                d.child(div().text_xs().text_color(c(p.ink_muted)).child("共享媒体仓暂无匹配素材，点击右上角『+ 上传本地素材』即可入库复用。"))
            })
            .child(div().flex().flex_wrap().gap(px(10.)).children(
                filtered.into_iter().enumerate().map(|(mi, m)| {
                    let aid = m["id"].as_str().unwrap_or("").to_owned();
                    let name = m["name"].as_str().unwrap_or(&aid).to_owned();
                    let cat = m["category"].as_str().unwrap_or("asset").to_owned();
                    let abs_p = m["abs_path"].as_str().unwrap_or("").to_owned();
                    let locked = m["locked_for_reuse"].as_bool().unwrap_or(false);
                    let is_img = m["media_kind"].as_str() == Some("image") && std::path::Path::new(&abs_p).is_file();
                    let vid_l = vault_id.clone();
                    let vid_d = vault_id.clone();
                    let aid_l = aid.clone();
                    let aid_d = aid.clone();
                    let abs_open = abs_p.clone();
                    div()
                        .w(px(236.))
                        .rounded(px(9.))
                        .bg(c(p.rail))
                        .border_1()
                        .border_color(c(if locked { p.ok_border } else { p.border }))
                        .overflow_hidden()
                        .v_flex()
                        .when(is_img, |x| {
                            x.child(
                                div()
                                    .w_full()
                                    .h(px(126.))
                                    .bg(c(p.gallery_frame))
                                    .child(img(PathBuf::from(&abs_p)).w_full().h_full().object_fit(ObjectFit::Cover)),
                            )
                        })
                        .child(
                            div()
                                .p(px(9.))
                                .v_flex()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .h_flex()
                                        .justify_between()
                                        .child(div().text_xs().font_semibold().child(name))
                                        .child(micro_badge(cat, p.ink_secondary, p.surface, p.border)),
                                )
                                .child(
                                    div()
                                        .h_flex()
                                        .gap(px(4.))
                                        .child(
                                            Button::new(SharedString::from(format!("mv-lock-{mi}")))
                                                .xsmall()
                                                .ghost()
                                                .label(if locked { "🔒 已锁复用" } else { "锁定复用" })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.mutate_media_vault_asset(vid_l.clone(), aid_l.clone(), "toggle_lock", cx);
                                                })),
                                        )
                                        .when(!abs_open.is_empty(), |x| {
                                            x.child(
                                                Button::new(SharedString::from(format!("mv-rev-{mi}")))
                                                    .xsmall()
                                                    .ghost()
                                                    .label("定位")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.open_local_file_via_backend(abs_open.clone(), true, cx);
                                                    })),
                                            )
                                        })
                                        .child(
                                            Button::new(SharedString::from(format!("mv-del-{mi}")))
                                                .xsmall()
                                                .ghost()
                                                .label("删除")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.mutate_media_vault_asset(vid_d.clone(), aid_d.clone(), "delete", cx);
                                                })),
                                        ),
                                ),
                        )
                }),
            ));
        self.a_modal_shell(format!("共享媒体资产仓 · {title}"), 820.0, body, div(), cx)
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
    ) -> Div {
        let p = self.p();
        let step_meta = step_id
            .as_deref()
            .and_then(|sid| self.xray_json.as_ref().and_then(|x| x["steps"].get(sid)));
        let ce = step_meta.and_then(|m| m.get("code_entry"));
        let freedom = step_meta
            .and_then(|m| m["freedom"].as_str())
            .unwrap_or("locked")
            .to_owned();
        let freedom_cn = match freedom.as_str() {
            "slot" => "有界插槽（允许换参/换配置，逻辑受控）",
            "vibe" => "精炼策略（AI 生成口，需严格核验输出契约）",
            _ => "确定性锁死（企业级稳定算法，严禁随意篡改）",
        };
        let tool_name = ce
            .and_then(|c| c["tool_binding"]["name"].as_str())
            .or_else(|| step_meta.and_then(|m| m["tool_name"].as_str()))
            .unwrap_or("")
            .to_owned();
        let tool_role = ce
            .and_then(|c| c["tool_binding"]["role"].as_str())
            .unwrap_or("")
            .to_owned();

        // 提取输入契约（step_args）：明确标出每个输入是来自插槽还是上游步骤
        let mut arg_lines: Vec<String> = Vec::new();
        if let Some(args_obj) = ce.and_then(|c| c["step_args"].as_object()) {
            for (k, v) in args_obj.iter().take(8) {
                let src = if let Some(inp) = v.get("input").and_then(Value::as_str) {
                    format!("← 入参插槽 `{inp}`")
                } else if let Some(st) = v.get("step").and_then(Value::as_str) {
                    let ptr = v.get("pointer").and_then(Value::as_str).unwrap_or("");
                    format!("← 上游步骤 `{st}` {ptr}")
                } else if let Some(s) = v.as_str() {
                    format!("= \"{s}\"")
                } else {
                    format!("= {v}")
                };
                arg_lines.push(format!("{k} {src}"));
            }
        }

        // 提取输出契约与企业接口规范（output_contract / interface_spec）
        let mut contract_lines: Vec<String> = Vec::new();
        if let Some(oc) = step_meta.and_then(|m| m.get("output_contract")).filter(|v| !v.is_null()) {
            if let Some(obj) = oc.as_object() {
                for (k, v) in obj.iter().take(6) {
                    let vs = v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string());
                    contract_lines.push(format!("{k}: {vs}"));
                }
            } else if let Some(s) = oc.as_str() {
                contract_lines.push(s.to_owned());
            }
        }
        if let Some(spec) = ce.and_then(|c| c.get("interface_spec")).filter(|v| !v.is_null()) {
            if let Some(obj) = spec.as_object() {
                for (k, v) in obj.iter().take(4) {
                    let vs = v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string());
                    contract_lines.push(format!("[接口规范] {k}: {vs}"));
                }
            } else if let Some(s) = spec.as_str() {
                contract_lines.push(format!("[接口规范] {s}"));
            }
        }

        // 提取锚点跳转与关联配置文件（slots.json）
        let anchors: Vec<(String, String, Option<String>, Option<usize>, Option<usize>)> = ce
            .and_then(|c| c["anchors"].as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| {
                        let lbl = a["label"].as_str()?.to_owned();
                        let file = a["file"].as_str().unwrap_or(&path).to_owned();
                        let sym = a["symbol"].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
                        let sl = a["start_line"].as_u64().map(|n| n as usize);
                        let el = a["end_line"].as_u64().map(|n| n as usize);
                        Some((lbl, file, sym, sl, el))
                    })
                    .collect()
            })
            .unwrap_or_default();

        let related_slot_files: Vec<(String, String)> = self
            .xray_json
            .as_ref()
            .and_then(|x| x["slots"].as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|sl| {
                        let f = sl["file"].as_str().filter(|s| !s.is_empty())?;
                        let t = sl["title"].as_str().or_else(|| sl["id"].as_str()).unwrap_or(f);
                        Some((t.split('（').next().unwrap_or(t).trim().to_owned(), f.to_owned()))
                    })
                    .take(6)
                    .collect()
            })
            .unwrap_or_default();

        // 即时静态企业规范体检（<1ms）
        let audit = analyze_step_code_compliance(&path, &content, &freedom);
        let audit_ok = !audit.has_secret_risk && audit.boundary_ok;
        let has_entry_window = start_line.is_some();
        let display_code = if focus_entry_only && has_entry_window {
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

        let cp = content.clone();
        let path_ai = path.clone();
        let audit_summary = format!(
            "文件: {path}\n入口: {} ({})\n规范体检: {}\n副作用: {}\n入参绑定:\n{}\n输出契约:\n{}",
            symbol.as_deref().unwrap_or("整文件"),
            match (start_line, end_line) {
                (Some(s), Some(e)) => format!("L{s}-L{e}"),
                (Some(s), None) => format!("L{s}+"),
                _ => format!("共 {} 行", audit.total_lines),
            },
            audit.compliance_label,
            audit.side_effects.join(" / "),
            if arg_lines.is_empty() { "（无显式 step_args）".into() } else { arg_lines.join("\n") },
            if contract_lines.is_empty() { "（按卡带工具默认返回契约）".into() } else { contract_lines.join("\n") },
        );
        let cp_summary = audit_summary.clone();

        // 用于切换「聚焦入口函数 / 完整文件」的克隆
        let t_tog = title.clone();
        let p_tog = path.clone();
        let c_tog = content.clone();
        let sid_tog = step_id.clone();
        let sym_tog = symbol.clone();
        let sl_tog = start_line;
        let el_tog = end_line;

        let body = div()
            .v_flex()
            .gap(px(10.))
            // 1. 企业规范与房间定位顶条
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(9.))
                    .bg(c(if audit_ok { p.ok_soft } else { p.warn_soft }))
                    .border_1()
                    .border_color(c(if audit_ok { p.ok_border } else { p.warn_border }))
                    .v_flex()
                    .gap(px(6.))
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
                                    .flex_wrap()
                                    .gap(px(6.))
                                    .child(micro_badge(
                                        audit.compliance_label.clone(),
                                        if audit_ok { p.ok } else { p.err },
                                        p.surface,
                                        if audit_ok { p.ok_border } else { p.err_border },
                                    ))
                                    .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(freedom_cn))
                                    .when(!tool_name.is_empty(), |d| {
                                        let lbl = if tool_role.is_empty() {
                                            format!("工具: {tool_name}")
                                        } else {
                                            format!("工具: {tool_name} ({tool_role})")
                                        };
                                        d.child(micro_badge(lbl, p.accent, p.accent_soft, p.accent_border))
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_muted))
                                    .child(format!(
                                        "{path} · {} 行{}",
                                        audit.total_lines,
                                        match (&symbol, start_line, end_line) {
                                            (Some(sym), Some(s), Some(e)) => format!(" · 入口 {sym}() L{s}–L{e}"),
                                            (Some(sym), _, _) => format!(" · 入口 {sym}()"),
                                            _ => String::new(),
                                        }
                                    )),
                            ),
                    )
                    // 副作用显式标签 + 风险详情
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .gap(px(5.))
                            .children(audit.side_effects.iter().map(|se| {
                                micro_badge(se.clone(), p.ink_secondary, p.surface, p.border)
                            })),
                    )
                    .when(audit.has_secret_risk || !audit.boundary_ok, |d| {
                        d.child(
                            div()
                                .p(px(7.))
                                .rounded(px(6.))
                                .bg(c(p.err_soft))
                                .border_1()
                                .border_color(c(p.err_border))
                                .v_flex()
                                .gap(px(2.))
                                .children(audit.secret_hits.iter().chain(audit.boundary_notes.iter()).map(|msg| {
                                    div().text_xs().text_color(c(p.err)).child(format!("• {msg}"))
                                })),
                        )
                    }),
            )
            // 2. 双栏输入/输出契约速览（无需翻 500 行代码即可看懂这间房的进出边界）
            .when(!arg_lines.is_empty() || !contract_lines.is_empty(), |d| {
                d.child(
                    div()
                        .h_flex()
                        .items_start()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .p(px(9.))
                                .rounded(px(8.))
                                .bg(c(p.surface_soft))
                                .border_1()
                                .border_color(c(p.border))
                                .v_flex()
                                .gap(px(3.))
                                .child(div().text_xs().font_semibold().text_color(c(p.ink)).child("📥 输入契约（读取哪些插槽/上游）"))
                                .when(arg_lines.is_empty(), |x| {
                                    x.child(div().text_xs().text_color(c(p.ink_muted)).child("无显式入参绑定"))
                                })
                                .children(arg_lines.iter().map(|l| {
                                    div().text_xs().text_color(c(p.ink_secondary)).child(l.clone())
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .p(px(9.))
                                .rounded(px(8.))
                                .bg(c(p.surface_soft))
                                .border_1()
                                .border_color(c(p.border))
                                .v_flex()
                                .gap(px(3.))
                                .child(div().text_xs().font_semibold().text_color(c(p.ink)).child("📤 输出契约与企业接口规范"))
                                .when(contract_lines.is_empty(), |x| {
                                    x.child(div().text_xs().text_color(c(p.ink_muted)).child("遵循卡带工具默认 JSON 输出结构"))
                                })
                                .children(contract_lines.iter().map(|l| {
                                    div().text_xs().text_color(c(p.ink_secondary)).child(l.clone())
                                })),
                        ),
                )
            })
            // 3. 视图聚焦开关 + 锚点跳转 + 关联配置文件快切
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .gap(px(5.))
                            .when(has_entry_window, |d| {
                                let label = if focus_entry_only {
                                    format!(
                                        "🎯 仅看本步入口 (L{}–L{}) · 点此展开全文件",
                                        start_line.unwrap_or(1),
                                        end_line.unwrap_or(audit.total_lines)
                                    )
                                } else {
                                    format!("📄 当前：完整文件 ({} 行) · 点此聚焦入口函数", audit.total_lines)
                                };
                                d.child(
                                    Button::new("cv-toggle-focus")
                                        .xsmall()
                                        .primary()
                                        .label(label)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.active_modal = AuthorModal::CodeViewer {
                                                title: t_tog.clone(),
                                                path: p_tog.clone(),
                                                content: c_tog.clone(),
                                                step_id: sid_tog.clone(),
                                                symbol: sym_tog.clone(),
                                                start_line: sl_tog,
                                                end_line: el_tog,
                                                focus_entry_only: !focus_entry_only,
                                            };
                                            cx.notify();
                                        })),
                                )
                            })
                            .children(anchors.into_iter().enumerate().map(|(ai, (albl, afile, asym, asl, ael))| {
                                let sid_a = step_id.clone();
                                Button::new(SharedString::from(format!("cv-anc-{ai}")))
                                    .xsmall()
                                    .ghost()
                                    .label(format!("⚓ {albl}"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_card_code_file(
                                            afile.clone(),
                                            format!("锚点代码 · {albl}"),
                                            sid_a.clone(),
                                            asym.clone(),
                                            asl,
                                            ael,
                                            cx,
                                        );
                                    }))
                            })),
                    )
                    .when(!related_slot_files.is_empty(), |d| {
                        d.child(
                            div()
                                .h_flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(4.))
                                .child(div().text_xs().text_color(c(p.ink_muted)).child("关联配置:"))
                                .children(related_slot_files.into_iter().enumerate().map(|(fi, (flbl, fpath))| {
                                    let is_cur = fpath == path;
                                    let sid_f = step_id.clone();
                                    Button::new(SharedString::from(format!("cv-slotf-{fi}")))
                                        .xsmall()
                                        .ghost()
                                        .label(if is_cur { format!("✓ {flbl}") } else { flbl.clone() })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_card_code_file(
                                                fpath.clone(),
                                                format!("可替换配置槽 · {flbl}"),
                                                sid_f.clone(),
                                                None,
                                                None,
                                                None,
                                                cx,
                                            );
                                        }))
                                })),
                        )
                    }),
            )
            // 4. 带真实原始行号的高亮可选中源码
            .child(
                div()
                    .p(px(12.))
                    .rounded(px(8.))
                    .bg(c(p.rail))
                    .border_1()
                    .border_color(c(p.border))
                    .child(selectable_code_block("cv-numbered-code", lang, &display_code)),
            );

        let footer = div()
            .h_flex()
            .gap(px(8.))
            .child(
                Button::new("cv-copy-spec")
                    .small()
                    .ghost()
                    .label("📋 复制契约与体检报告")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_text(cp_summary.clone(), "源码契约与企业体检报告", cx);
                    })),
            )
            .child(
                Button::new("cv-copy")
                    .small()
                    .ghost()
                    .label("复制全部源码")
                    .on_click(cx.listener(move |this, _, _, cx| this.copy_text(cp.clone(), "节点源码", cx))),
            )
            .child(
                Button::new("cv-ask-ai")
                    .small()
                    .primary()
                    .label("🎯 让 AI 按企业规范审查 / 修改此步")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_modal = AuthorModal::None;
                        this.pick_target_for_ai(
                            format!("企业代码审阅 · {path_ai}"),
                            json!({"kind": "code_file", "file": path_ai, "audit_summary": audit_summary}),
                            cx,
                        );
                    })),
            );
        self.a_modal_shell(title, 980.0, body, footer, cx)
    }

    /// 完整可达的运行态实例镜像弹窗（接入 `instance_list` / `instance_create` / `instance_toggle` / `instance_wake`）
    fn render_runtime_mirror_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let card_title = self.card_json["title"]
            .as_str()
            .unwrap_or(&self.selected_card_id)
            .to_owned();
        let body = div()
            .v_flex()
            .gap(px(10.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(c(p.ink_muted)).child("实时同步本机运行台房间状态，支持直接建房、启停或唤醒一轮："))
                    .child(
                        div()
                            .h_flex()
                            .gap(px(6.))
                            .child(
                                Button::new("rm-refresh")
                                    .xsmall()
                                    .ghost()
                                    .label("刷新")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_runtime_mirror_modal(cx))),
                            )
                            .child(
                                Button::new("rm-quick-create")
                                    .xsmall()
                                    .primary()
                                    .label(format!("+ 以「{card_title}」建新房"))
                                    .on_click(cx.listener(|this, _, _, cx| this.create_runtime_mirror_instance(cx))),
                            ),
                    ),
            )
            .when(self.runtime_mirror_instances.is_empty(), |d| {
                d.child(div().text_xs().text_color(c(p.ink_muted)).child("当前运行台尚无房间实例，可点击右上角快速创建。"))
            })
            .children(self.runtime_mirror_instances.iter().enumerate().map(|(i, inst)| {
                let id = inst["id"].as_str().unwrap_or("").to_owned();
                let name = inst["name"].as_str().unwrap_or(&id).to_owned();
                let st = inst["status"].as_str().unwrap_or("paused").to_owned();
                let is_paused = st == "paused";
                let id_w = id.clone();
                let id_t = id.clone();
                div()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(c(p.rail))
                    .border_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(7.))
                            .child(status_dot(if st == "active" { p.ok } else { p.ink_muted }))
                            .child(div().text_xs().font_semibold().child(format!("{name} ({st})"))),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap(px(5.))
                            .child(
                                Button::new(SharedString::from(format!("rm-tog-{i}")))
                                    .xsmall()
                                    .ghost()
                                    .label(if is_paused { "恢复值班" } else { "暂停" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_runtime_mirror_instance(id_t.clone(), is_paused, cx);
                                    })),
                            )
                            .child(
                                Button::new(SharedString::from(format!("rm-wake-{i}")))
                                    .xsmall()
                                    .primary()
                                    .label("▶ 唤醒一轮")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.wake_runtime_mirror_instance(id_w.clone(), cx);
                                    })),
                            ),
                    )
            }));
        self.a_modal_shell("运行态实例镜像与快速建房", 700.0, body, div(), cx)
    }

    /// 升级版设计台 3 分页设置弹窗（外观主题 / 外部驱动探测+新增+删除 / MCP 桥接配置）
    fn render_author_settings_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let tab_bar = div().h_flex().gap(px(6.)).children(
            [
                (AuthorSettingsTab::Theme, "外观主题"),
                (AuthorSettingsTab::Drivers, "外部 Agent 驱动"),
                (AuthorSettingsTab::McpHub, "MCP 桥接中心"),
            ]
            .into_iter()
            .map(|(t, lbl)| {
                let act = self.settings_tab == t;
                div()
                    .id(SharedString::from(format!("aset-tab-{t:?}")))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(px(7.))
                    .bg(c(if act { p.accent_soft } else { p.recess }))
                    .border_1()
                    .border_color(c(if act { p.accent_border } else { p.border }))
                    .text_xs()
                    .font_semibold()
                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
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
                .child(div().text_xs().font_semibold().child("界面浅色 / 夜间主题"))
                .child(div().h_flex().gap(px(8.)).children(
                    [CfThemeVariant::Warm, CfThemeVariant::Pure, CfThemeVariant::Dark]
                        .into_iter()
                        .map(|v| {
                            let act = self.theme == v;
                            div()
                                .id(SharedString::from(format!("ath-{v:?}")))
                                .flex_1()
                                .cursor_pointer()
                                .p(px(10.))
                                .rounded(px(8.))
                                .bg(c(if act { p.accent_soft } else { p.rail }))
                                .border_1()
                                .border_color(c(if act { p.accent } else { p.border }))
                                .text_xs()
                                .font_semibold()
                                .on_click(cx.listener(move |this, _, _, cx| this.switch_theme(v, cx)))
                                .child(v.label())
                        }),
                )),
            AuthorSettingsTab::Drivers => div()
                .v_flex()
                .gap(px(10.))
                .child(div().text_xs().font_semibold().child("已探测本机外部 Agent 驱动（支持切换与删除自定义驱动）"))
                .child(div().v_flex().gap(px(6.)).children(
                    self.agent_drivers.iter().enumerate().map(|(di, drv)| {
                        let did = drv["manifest"]["id"].as_str().unwrap_or("").to_owned();
                        let dname = drv["manifest"]["name"].as_str().unwrap_or(&did).to_owned();
                        let avail = drv["available"].as_bool().unwrap_or(false);
                        let is_custom = did.starts_with("custom-")
                            || drv["manifest"]["vendor"].as_str() == Some("custom");
                        let act = did == self.active_driver_id;
                        let did_sw = did.clone();
                        let did_del = did.clone();
                        div()
                            .p(px(9.))
                            .rounded(px(8.))
                            .bg(c(if act { p.accent_soft } else { p.rail }))
                            .border_1()
                            .border_color(c(if act { p.accent_border } else { p.border }))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(div().text_xs().font_semibold().child(dname))
                                    .child(micro_badge(
                                        if avail { "可用" } else { "未检测" },
                                        if avail { p.ok } else { p.ink_muted },
                                        if avail { p.ok_soft } else { p.recess },
                                        if avail { p.ok_border } else { p.border },
                                    )),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(5.))
                                    .child(
                                        Button::new(SharedString::from(format!("drv-use-{di}")))
                                            .xsmall()
                                            .ghost()
                                            .label(if act { "使用中" } else { "切换" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.switch_agent_driver(did_sw.clone(), cx);
                                            })),
                                    )
                                    .when(is_custom, |x| {
                                        x.child(
                                            Button::new(SharedString::from(format!("drv-del-{di}")))
                                                .xsmall()
                                                .danger()
                                                .label("删除")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.delete_custom_agent_driver(did_del.clone(), cx);
                                                })),
                                        )
                                    }),
                            )
                    }),
                ))
                .child(div().pt(px(6.)).text_xs().font_semibold().child("添加自定义外部 Agent SDK / CLI 驱动"))
                .child(
                    div()
                        .h_flex()
                        .gap(px(6.))
                        .child(div().flex_1().child(Input::new(&self.custom_drv_cmd_input).small()))
                        .child(div().flex_1().child(Input::new(&self.custom_drv_args_input).small()))
                        .child(
                            Button::new("save-cdrv")
                                .small()
                                .primary()
                                .label("保存驱动")
                                .on_click(cx.listener(|this, _, _, cx| this.save_custom_agent_driver(cx))),
                        ),
                ),
            AuthorSettingsTab::McpHub => {
                let mcp_json = self
                    .agent_bridge_status
                    .as_ref()
                    .and_then(|s| s.get("mcp_config").or(Some(s)))
                    .and_then(|v| serde_json::to_string_pretty(v).ok())
                    .unwrap_or_else(|| "正在获取 author-mcp 状态…".into());
                let cp = mcp_json.clone();
                div()
                    .v_flex()
                    .gap(px(10.))
                    .child(div().text_xs().font_semibold().child("外部 AI（Cursor / Claude / Antigravity）直连 author-mcp 桥接配置"))
                    .child(
                        div()
                            .p(px(10.))
                            .rounded(px(8.))
                            .bg(c(p.rail))
                            .child(selectable_code_block("mcp-cfg-json", "json", &mcp_json)),
                    )
                    .child(
                        div().h_flex().justify_end().child(
                            Button::new("mcp-copy-cfg")
                                .small()
                                .primary()
                                .label("复制 MCP 配置 JSON")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_text(cp.clone(), "MCP 配置", cx);
                                })),
                        ),
                    )
            }
        };

        let body = div().v_flex().gap(px(14.)).child(tab_bar).child(content);
        self.a_modal_shell("设计台设置、代理驱动与 MCP 桥接", 680.0, body, div(), cx)
    }
}
