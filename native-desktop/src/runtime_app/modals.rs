//! 客户运行台全局弹窗总成（新建房间含预设/每日时刻/漏跑/下游联动、环境密钥汇总、管家引擎含沙箱驱动与确认策略、外观主题、大图灯箱、可浏览可回填的原料快览）。

use crate::bootstrap;
use crate::pkg_archive::{PackageImportOutcome, PackageInspectPreview};
use crate::runtime_app::RuntimeDeskApp;
use crate::runtime_app::state::*;
use crate::theme::{CfThemeVariant, c};
use crate::widgets::{icon_label, micro_badge, micro_icon_badge, selectable_code_block, selectable_markdown};
use crate::win_shell;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, StyledExt};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ObjectFit, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, StyledImage as _, Window, div, img, px, rgba,
};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

impl RuntimeDeskApp {
    pub fn render_active_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let content = match self.active_modal.clone() {
            RuntimeModal::None => return div().into_any_element(),
            RuntimeModal::Onboarding => self.render_onboarding_modal(cx),
            RuntimeModal::ImportPackage {
                preview,
                error,
                importing,
                installed,
            } => self.render_import_package_modal(preview, error, importing, installed, cx),
            RuntimeModal::CreateInstance => self.render_create_modal(window, cx),
            RuntimeModal::EnvHealth => self.render_env_health_modal(cx),
            RuntimeModal::OpsControl => self.render_ops_control_modal(cx),
            RuntimeModal::StewardEngine => self.render_steward_engine_modal(cx),
            RuntimeModal::ThemeSettings => self.render_theme_modal(cx),
            RuntimeModal::ImageLightbox { title, path } => self.render_lightbox_modal(title, path, cx),
            RuntimeModal::MaterialPreview {
                card_id,
                input_key,
                for_create,
                title,
                subtitle,
                active_rel,
                content,
                datastore_summary,
                available_files,
            } => self.render_material_preview_modal(
                card_id,
                input_key,
                for_create,
                title,
                subtitle,
                active_rel,
                content,
                datastore_summary,
                available_files,
                cx,
            ),
        };

        div()
            .id("runtime-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x14151C78))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.active_modal = RuntimeModal::None;
                cx.notify();
            }))
            .child(
                div()
                    .id("runtime-modal-card-guard")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(content),
            )
            .into_any_element()
    }

    fn modal_shell(
        &self,
        title: impl Into<SharedString>,
        width: f32,
        body: Div,
        footer: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        div()
            .w(px(width))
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
                        Button::new("modal-x-close")
                            .xsmall()
                            .ghost()
                            .label("关闭 (Esc)")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_modal = RuntimeModal::None;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().p(px(18.)).child(body).overflow_y_scrollbar())
            .child(
                div()
                    .px(px(18.))
                    .py(px(12.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(footer),
            )
    }

    fn render_create_modal(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let selected_card = self.catalog_cards.get(self.create_card_idx).cloned();
        let card_id = selected_card
            .as_ref()
            .and_then(|c| c["id"].as_str())
            .unwrap_or("")
            .to_owned();
        let presets: Vec<Value> = selected_card
            .as_ref()
            .and_then(|c| c["presets"].as_array())
            .cloned()
            .unwrap_or_default();

        let card_pills = div().flex().flex_wrap().gap(px(6.)).children(
            self.catalog_cards.iter().enumerate().map(|(i, card)| {
                let act = i == self.create_card_idx;
                let title = card["title"]
                    .as_str()
                    .or_else(|| card["id"].as_str())
                    .unwrap_or("卡带")
                    .to_owned();
                div()
                    .id(SharedString::from(format!("ccard-{i}")))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(px(6.))
                    .bg(c(if act { p.accent_soft } else { p.recess }))
                    .border_1()
                    .border_color(c(if act { p.accent_border } else { p.border }))
                    .text_xs()
                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.create_card_idx = i;
                        this.rebuild_create_dynamic_inputs(window, cx);
                        cx.notify();
                    }))
                    .child(title)
            }),
        );

        let mut body = div()
            .v_flex()
            .gap(px(12.))
            .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("1. 选择卡带"))
            .child(card_pills);

        // 场景预设快捷条（对齐 WebView renderPresetBar）
        if !presets.is_empty() {
            body = body
                .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("场景预设一键填入"))
                .child(div().flex().flex_wrap().gap(px(6.)).children(
                    presets.into_iter().enumerate().map(|(pi, pr)| {
                        let pid = pr["id"].as_str().unwrap_or("").to_owned();
                        let pname = pr["name"].as_str().unwrap_or(&pid).to_owned();
                        let act = pid == self.create_selected_preset_id;
                        div()
                            .id(SharedString::from(format!("cpreset-{pi}")))
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(c(if act { p.accent_soft } else { p.surface_soft }))
                            .border_1()
                            .border_color(c(if act { p.accent } else { p.border }))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(if act { p.accent } else { p.ink_secondary }))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.apply_preset_to_create(&pr, window, cx);
                            }))
                            .child(pname)
                    }),
                ));
        }

        body = body
            .child(
                div()
                    .v_flex()
                    .gap(px(4.))
                    .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("2. 房间名称"))
                    .child(Input::new(&self.create_name_input).small()),
            )
            .child(
                div()
                    .v_flex()
                    .gap(px(8.))
                    .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("3. 运行节奏、限时定量与漏跑策略"))
                    .child(
                        div().h_flex().gap(px(6.)).children(
                            [("manual", "手动"), ("interval", "定时每隔N秒"), ("daily_at", "每日时刻")]
                                .into_iter()
                                .map(|(k, lbl)| {
                                    let act = self.create_trigger_kind == k;
                                    div()
                                        .id(SharedString::from(format!("ctrig-{k}")))
                                        .cursor_pointer()
                                        .px(px(10.))
                                        .py(px(4.))
                                        .rounded(px(6.))
                                        .bg(c(if act { p.accent_soft } else { p.recess }))
                                        .border_1()
                                        .border_color(c(if act { p.accent_border } else { p.border }))
                                        .text_xs()
                                        .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.create_trigger_kind = k.into();
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                }),
                        ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap(px(8.))
                            .when(self.create_trigger_kind == "interval", |d| {
                                d.child(
                                    div()
                                        .flex_1()
                                        .v_flex()
                                        .gap(px(3.))
                                        .child(div().text_xs().text_color(c(p.ink_muted)).child("间隔（秒）"))
                                        .child(Input::new(&self.create_interval_input).small()),
                                )
                            })
                            .when(self.create_trigger_kind == "daily_at", |d| {
                                d.child(
                                    div()
                                        .flex_1()
                                        .v_flex()
                                        .gap(px(3.))
                                        .child(div().text_xs().text_color(c(p.ink_muted)).child("每日触发时刻 (HH:MM)"))
                                        .child(Input::new(&self.create_daily_input).small()),
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .v_flex()
                                    .gap(px(3.))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child("限时（小时，0=常驻）"))
                                    .child(Input::new(&self.create_run_hours_input).small()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .v_flex()
                                    .gap(px(3.))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child("定量（轮数，0=不限）"))
                                    .child(Input::new(&self.create_max_rounds_input).small()),
                            )
                            .child(
                                div()
                                    .w(px(110.))
                                    .v_flex()
                                    .gap(px(3.))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child("漏跑询问阈值"))
                                    .child(Input::new(&self.create_missed_input).small()),
                            ),
                    ),
            );

        // 下游联动唤醒房间选择器（create_wake_target）
        if !self.instances.is_empty() {
            body = body.child(
                div()
                    .v_flex()
                    .gap(px(5.))
                    .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("4. 本房出片后联动唤醒下游房间（可选）"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(5.))
                            .child(
                                div()
                                    .id("cwake-none")
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(5.))
                                    .bg(c(if self.create_wake_target.is_empty() { p.accent_soft } else { p.recess }))
                                    .border_1()
                                    .border_color(c(if self.create_wake_target.is_empty() { p.accent_border } else { p.border }))
                                    .text_xs()
                                    .text_color(c(if self.create_wake_target.is_empty() { p.accent } else { p.ink_secondary }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.create_wake_target.clear();
                                        cx.notify();
                                    }))
                                    .child("不联动"),
                            )
                            .children(self.instances.iter().enumerate().map(|(ii, inst)| {
                                let iid = inst["id"].as_str().unwrap_or("").to_owned();
                                let iname = inst["name"].as_str().unwrap_or(&iid).to_owned();
                                let act = self.create_wake_target == iid;
                                let iid_c = iid.clone();
                                div()
                                    .id(SharedString::from(format!("cwake-{ii}")))
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(5.))
                                    .bg(c(if act { p.accent_soft } else { p.recess }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else { p.border }))
                                    .text_xs()
                                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.create_wake_target = iid_c.clone();
                                        cx.notify();
                                    }))
                                    .child(iname)
                            })),
                    ),
            );
        }

        // 5. 按 card.inputs 声明顺序渲染初始参数（带中文标题、说明、枚举芯片及原料快览回填）
        body = body.child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("5. 卡带初始参数"));
        for k in &self.create_input_order {
            let Some(ent) = self.create_dynamic_inputs.get(k) else {
                continue;
            };
            let meta = selected_card
                .as_ref()
                .and_then(|c| c["inputs"].as_array())
                .and_then(|arr| arr.iter().find(|i| i["key"].as_str() == Some(k.as_str())));
            let lbl = meta
                .and_then(|m| m["label"].as_str())
                .unwrap_or(k.as_str())
                .to_owned();
            let desc = meta
                .and_then(|m| m["description"].as_str())
                .unwrap_or("")
                .to_owned();
            let choices: Vec<(String, String)> = meta
                .and_then(|m| m["choices"].as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(|val| {
                            let cl = meta
                                .and_then(|m| m["choice_labels"][val].as_str())
                                .unwrap_or(val)
                                .to_owned();
                            (val.to_owned(), cl)
                        })
                        .collect()
                })
                .unwrap_or_default();
            let cur_val = ent.read(cx).value().to_string();
            let cid_p = card_id.clone();
            let key_p = k.clone();
            let val_p = cur_val.clone();

            let mut row = div()
                .v_flex()
                .gap(px(4.))
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().font_medium().text_color(c(p.ink_secondary)).child(format!("{lbl} ({k})")))
                        .child(
                            Button::new(SharedString::from(format!("cprev-{k}")))
                                .xsmall()
                                .ghost()
                                .label("原料快览")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.preview_input_material_for_card(
                                        cid_p.clone(),
                                        key_p.clone(),
                                        val_p.clone(),
                                        true,
                                        cx,
                                    );
                                })),
                        ),
                )
                .when(!desc.is_empty(), |x| {
                    x.child(div().text_xs().text_color(c(p.ink_muted)).child(desc))
                })
                .child(Input::new(ent).small());

            if !choices.is_empty() {
                let ent_c = ent.clone();
                row = row.child(div().flex().flex_wrap().gap(px(4.)).children(
                    choices.into_iter().enumerate().map(move |(ci, (val, clbl))| {
                        let sel = val == cur_val;
                        let ent_btn = ent_c.clone();
                        div()
                            .id(SharedString::from(format!("cch-{k}-{ci}")))
                            .cursor_pointer()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(5.))
                            .bg(c(if sel { p.accent_soft } else { p.recess }))
                            .border_1()
                            .border_color(c(if sel { p.accent_border } else { p.border }))
                            .text_xs()
                            .text_color(c(if sel { p.accent } else { p.ink_secondary }))
                            .on_click(move |_, window, cx| {
                                ent_btn.update(cx, |s, cx| s.set_value(val.clone(), window, cx));
                            })
                            .child(clbl)
                    }),
                ));
            }
            body = body.child(row);
        }

        let footer = div()
            .h_flex()
            .gap(px(8.))
            .child(
                Button::new("create-cancel")
                    .small()
                    .ghost()
                    .label("取消")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_modal = RuntimeModal::None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("create-submit")
                    .small()
                    .primary()
                    .label("创建并进入")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.submit_create_instance(window, cx);
                    })),
            );

        self.modal_shell("新建产线房间", 700.0, body, footer, cx)
    }

    fn render_env_health_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let keys = self
            .env_health
            .as_ref()
            .and_then(|v| v["keys"].as_array())
            .cloned()
            .unwrap_or_default();
        let tools = self
            .env_health
            .as_ref()
            .and_then(|v| v["tools"].as_array())
            .cloned()
            .unwrap_or_default();

        let keys_ok = keys.iter().filter(|k| k["configured"].as_bool() == Some(true)).count();
        let tools_ok = tools
            .iter()
            .filter(|t| t["ready"].as_bool().or_else(|| t["ok"].as_bool()) == Some(true))
            .count();

        let mut body = div()
            .v_flex()
            .gap(px(14.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().font_semibold().child("核心模型 API 密钥（一键写入本机环境与 local.env）"))
                    .child(micro_badge(
                        format!("密钥 {keys_ok}/{} · 组件 {tools_ok}/{}", keys.len(), tools.len()),
                        if keys_ok > 0 && tools_ok == tools.len() { p.ok } else { p.warn },
                        if keys_ok > 0 && tools_ok == tools.len() { p.ok_soft } else { p.warn_soft },
                        if keys_ok > 0 && tools_ok == tools.len() { p.ok_border } else { p.warn_border },
                    )),
            );

        for k in keys {
            let id = k["id"].as_str().unwrap_or("").to_owned();
            let label = k["label"].as_str().unwrap_or(&id).to_owned();
            let usage = k["usage"].as_str().unwrap_or("").to_owned();
            let masked = k["masked"].as_str().unwrap_or("").to_owned();
            let source = k["source"].as_str().unwrap_or("").to_owned();
            let configured = k["configured"].as_bool().unwrap_or(false);
            let id_clear = id.clone();
            if let Some(ent) = self.env_key_inputs.get(&id) {
                body = body.child(
                    div()
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(c(p.rail))
                        .border_1()
                        .border_color(c(p.border))
                        .v_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .h_flex()
                                .justify_between()
                                .child(
                                    div()
                                        .v_flex()
                                        .gap(px(2.))
                                        .child(div().text_xs().font_semibold().child(label))
                                        .when(!usage.is_empty(), |x| {
                                            x.child(div().text_xs().text_color(c(p.ink_muted)).child(usage))
                                        }),
                                )
                                .child(
                                    div()
                                        .h_flex()
                                        .gap(px(6.))
                                        .child(micro_badge(
                                            if configured {
                                                if masked.is_empty() {
                                                    format!("已配置 · {source}")
                                                } else {
                                                    format!("{masked} · {source}")
                                                }
                                            } else {
                                                "未配置".into()
                                            },
                                            if configured { p.ok } else { p.warn },
                                            if configured { p.ok_soft } else { p.warn_soft },
                                            if configured { p.ok_border } else { p.warn_border },
                                        ))
                                        .when(configured, |d| {
                                            d.child(
                                                Button::new(SharedString::from(format!("eh-clr-{id}")))
                                                    .xsmall()
                                                    .ghost()
                                                    .label("清空")
                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                        this.save_env_keys(Some(id_clear.clone()), window, cx);
                                                    })),
                                            )
                                        }),
                                ),
                        )
                        .child(Input::new(ent).small()),
                );
            }
        }

        body = body
            .child(div().mt(px(4.)).text_xs().font_semibold().child("本机实拍取证与多媒体组件"))
            .child(div().flex().flex_wrap().gap(px(8.)).children(
                tools.into_iter().map(|t| {
                    let name = t["label"]
                        .as_str()
                        .or_else(|| t["name"].as_str())
                        .or_else(|| t["id"].as_str())
                        .unwrap_or("tool")
                        .to_owned();
                    let ok = t["ready"]
                        .as_bool()
                        .or_else(|| t["ok"].as_bool())
                        .unwrap_or(false);
                    let detail = t["detail"].as_str().unwrap_or("").to_owned();
                    let badge_txt = if ok && !detail.is_empty() {
                        format!("{name} · {detail}")
                    } else {
                        format!("{name} · {}", if ok { "就绪" } else { "缺失" })
                    };
                    micro_badge(
                        badge_txt,
                        if ok { p.ok } else { p.warn },
                        if ok { p.ok_soft } else { p.warn_soft },
                        if ok { p.ok_border } else { p.warn_border },
                    )
                }),
            ))
            .when_some(self.env_status_note.clone(), |d, note| {
                d.child(
                    div()
                        .p(px(8.))
                        .rounded(px(6.))
                        .bg(c(p.accent_soft))
                        .text_xs()
                        .font_semibold()
                        .text_color(c(p.accent))
                        .child(note),
                )
            });

        let footer = div()
            .h_flex()
            .gap(px(8.))
            .child(
                Button::new("eh-recheck")
                    .small()
                    .ghost()
                    .label("重新体检")
                    .on_click(cx.listener(|this, _, window, cx| this.open_env_health_modal(window, cx))),
            )
            .child(
                Button::new("eh-save")
                    .small()
                    .primary()
                    .label("保存密钥并生效")
                    .on_click(cx.listener(|this, _, window, cx| this.save_env_keys(None, window, cx))),
            );

        self.modal_shell("环境与 API 密钥体检", 660.0, body, footer, cx)
    }

    fn render_steward_engine_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let probed_drivers: Vec<Value> = self
            .steward_engine
            .as_ref()
            .and_then(|e| e["agent_drivers"].as_array())
            .cloned()
            .unwrap_or_default();

        let mut body = div()
            .v_flex()
            .gap(px(12.))
            .child(
                div().h_flex().gap(px(8.)).children(
                    [("api_direct", "模型直连（推荐）"), ("agent_driver", "外部 Agent 沙箱驱动")]
                        .into_iter()
                        .map(|(m, lbl)| {
                            let act = self.se_mode == m;
                            div()
                                .id(SharedString::from(format!("semode-{m}")))
                                .flex_1()
                                .cursor_pointer()
                                .p(px(10.))
                                .rounded(px(8.))
                                .bg(c(if act { p.accent_soft } else { p.rail }))
                                .border_1()
                                .border_color(c(if act { p.accent_border } else { p.border }))
                                .text_xs()
                                .font_semibold()
                                .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.se_mode = m.into();
                                    cx.notify();
                                }))
                                .child(lbl)
                        }),
                ),
            );

        if self.se_mode == "agent_driver" {
            let defaults = vec![
                ("antigravity", "Antigravity (agy)"),
                ("claude-code", "Claude Code"),
                ("codex", "OpenAI Codex"),
                ("gemini-cli", "Gemini CLI"),
                ("custom", "自定义外部命令"),
            ];
            body = body
                .child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child("选择本机外部 Agent 沙箱驱动"))
                .child(div().flex().flex_wrap().gap(px(6.)).children(
                    defaults.into_iter().map(|(did, dname)| {
                        let probe = probed_drivers.iter().find(|d| d["id"].as_str() == Some(did));
                        let avail = probe.and_then(|d| d["available"].as_bool()).unwrap_or(did == "custom");
                        let act = self.se_agent_driver_id == did;
                        div()
                            .id(SharedString::from(format!("sedrv-{did}")))
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(6.))
                            .rounded(px(7.))
                            .bg(c(if act { p.accent_soft } else { p.rail }))
                            .border_1()
                            .border_color(c(if act { p.accent } else { p.border }))
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.se_agent_driver_id = did.into();
                                cx.notify();
                            }))
                            .child(div().text_xs().font_semibold().text_color(c(if act { p.accent } else { p.ink })).child(dname))
                            .child(micro_badge(
                                if avail { "就绪" } else { "未装" },
                                if avail { p.ok } else { p.ink_muted },
                                if avail { p.ok_soft } else { p.recess },
                                if avail { p.ok_border } else { p.border },
                            ))
                    }),
                ));

            if self.se_agent_driver_id == "custom" {
                body = body
                    .child(
                        div()
                            .h_flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .v_flex()
                                    .gap(px(3.))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child("自定义可执行命令"))
                                    .child(Input::new(&self.se_custom_cmd_input).small()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .v_flex()
                                    .gap(px(3.))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child("启动参数"))
                                    .child(Input::new(&self.se_custom_args_input).small()),
                            ),
                    )
                    .child(
                        div().h_flex().items_center().gap(px(6.)).child(
                            div().text_xs().text_color(c(p.ink_muted)).child("通信协议："),
                        ).children(
                            [("acp", "ACP (stdio)"), ("cli_prompt", "CLI 单次 Prompt")]
                                .into_iter()
                                .map(|(pk, plbl)| {
                                    let act = self.se_custom_protocol == pk;
                                    div()
                                        .id(SharedString::from(format!("secp-{pk}")))
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(3.))
                                        .rounded(px(5.))
                                        .bg(c(if act { p.accent_soft } else { p.recess }))
                                        .border_1()
                                        .border_color(c(if act { p.accent_border } else { p.border }))
                                        .text_xs()
                                        .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.se_custom_protocol = pk.into();
                                            cx.notify();
                                        }))
                                        .child(plbl)
                                }),
                        ),
                    );
            }
        } else {
            // 服务商快捷预设（一键填 protocol/base_url/model）
            let prov_presets = [
                ("deepseek", "DeepSeek", "openai_chat", "https://api.deepseek.com/v1", "deepseek-chat"),
                ("openai", "OpenAI", "openai_chat", "https://api.openai.com/v1", "gpt-4o-mini"),
                ("anthropic", "Anthropic", "anthropic", "https://api.anthropic.com/v1", "claude-3-5-sonnet-latest"),
                ("ollama", "Ollama 本机", "openai_chat", "http://127.0.0.1:11434/v1", "qwen2.5:14b"),
            ];
            body = body
                .child(
                    div().flex().flex_wrap().items_center().gap(px(5.)).child(
                        div().text_xs().text_color(c(p.ink_muted)).child("快捷预设："),
                    ).children(prov_presets.into_iter().map(|(pid, plbl, proto, url, model)| {
                        div()
                            .id(SharedString::from(format!("sepre-{pid}")))
                            .cursor_pointer()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(5.))
                            .bg(c(p.recess))
                            .border_1()
                            .border_color(c(p.border))
                            .text_xs()
                            .text_color(c(p.ink_secondary))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.se_protocol = proto.into();
                                this.se_provider_input.update(cx, |s, cx| s.set_value(pid, window, cx));
                                this.se_base_url_input.update(cx, |s, cx| s.set_value(url, window, cx));
                                this.se_model_input.update(cx, |s, cx| s.set_value(model, window, cx));
                                cx.notify();
                            }))
                            .child(plbl)
                    })),
                )
                .child(
                    div()
                        .h_flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .v_flex()
                                .gap(px(3.))
                                .child(div().text_xs().text_color(c(p.ink_muted)).child("服务商"))
                                .child(Input::new(&self.se_provider_input).small()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .v_flex()
                                .gap(px(3.))
                                .child(div().text_xs().text_color(c(p.ink_muted)).child("模型名称"))
                                .child(Input::new(&self.se_model_input).small()),
                        ),
                )
                .child(
                    div().h_flex().items_center().gap(px(6.)).child(
                        div().text_xs().text_color(c(p.ink_muted)).child("接口协议："),
                    ).children(
                        [("openai_chat", "OpenAI 兼容 (Chat)"), ("anthropic", "Anthropic Messages")]
                            .into_iter()
                            .map(|(pk, plbl)| {
                                let act = self.se_protocol == pk;
                                div()
                                    .id(SharedString::from(format!("seproto-{pk}")))
                                    .cursor_pointer()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(5.))
                                    .bg(c(if act { p.accent_soft } else { p.recess }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else { p.border }))
                                    .text_xs()
                                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.se_protocol = pk.into();
                                        cx.notify();
                                    }))
                                    .child(plbl)
                            }),
                    ),
                )
                .child(
                    div()
                        .v_flex()
                        .gap(px(3.))
                        .child(div().text_xs().text_color(c(p.ink_muted)).child("Base URL"))
                        .child(Input::new(&self.se_base_url_input).small()),
                )
                .child(
                    div()
                        .h_flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .v_flex()
                                .gap(px(3.))
                                .child(div().text_xs().text_color(c(p.ink_muted)).child("API Key（留空保持不变，支持 env:VAR）"))
                                .child(Input::new(&self.se_api_key_input).small()),
                        )
                        .child(
                            div()
                                .w(px(110.))
                                .v_flex()
                                .gap(px(3.))
                                .child(div().text_xs().text_color(c(p.ink_muted)).child("超时（秒）"))
                                .child(Input::new(&self.se_timeout_input).small()),
                        ),
                )
                .child(
                    div()
                        .v_flex()
                        .gap(px(3.))
                        .child(div().text_xs().text_color(c(p.ink_muted)).child("联网检索密钥（Tavily / DeepSeek Search，可选）"))
                        .child(Input::new(&self.se_search_key_input).small()),
                );
        }

        // 高危操作确认策略（全局通用）
        body = body
            .child(
                div()
                    .pt(px(6.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().font_semibold().text_color(c(p.ink_secondary)).child("管家操作确认策略"))
                    .child(
                        div().h_flex().gap(px(6.)).children(
                            [("confirm_high_risk", "高危需确认（推荐）"), ("confirm_all", "全部操作需确认")]
                                .into_iter()
                                .map(|(pk, plbl)| {
                                    let act = self.confirm_policy == pk;
                                    div()
                                        .id(SharedString::from(format!("sepol-{pk}")))
                                        .cursor_pointer()
                                        .px(px(9.))
                                        .py(px(3.))
                                        .rounded(px(5.))
                                        .bg(c(if act { p.accent_soft } else { p.recess }))
                                        .border_1()
                                        .border_color(c(if act { p.accent_border } else { p.border }))
                                        .text_xs()
                                        .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.confirm_policy = pk.into();
                                            cx.notify();
                                        }))
                                        .child(plbl)
                                }),
                        ),
                    ),
            )
            .when_some(self.se_test_note.clone(), |d, n| {
                d.child(
                    div()
                        .p(px(8.))
                        .rounded(px(6.))
                        .bg(c(if n.starts_with('⚠') { p.err_soft } else { p.accent_soft }))
                        .text_xs()
                        .font_semibold()
                        .text_color(c(if n.starts_with('⚠') { p.err } else { p.accent }))
                        .child(n),
                )
            });

        let footer = div()
            .h_flex()
            .gap(px(8.))
            .child(
                Button::new("se-test")
                    .small()
                    .ghost()
                    .label("保存并测试连接")
                    .on_click(cx.listener(|this, _, _, cx| this.test_steward_engine(cx))),
            )
            .child(
                Button::new("se-save")
                    .small()
                    .primary()
                    .label("保存设置")
                    .on_click(cx.listener(|this, _, _, cx| this.save_steward_engine(cx))),
            );

        self.modal_shell("管家 AI 引擎配置", 640.0, body, footer, cx)
    }

    fn render_onboarding_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let data_dir = bootstrap::clean_path_str(&bootstrap::default_app_data_root());
        let data_dir_open = bootstrap::default_app_data_root();
        let env_ok = self
            .env_health
            .as_ref()
            .and_then(|v| v["all_core_ready"].as_bool())
            .unwrap_or(false);
        let cards_cnt = self.catalog_cards.len();

        let body = div()
            .v_flex()
            .gap(px(12.))
            .child(
                div()
                    .p(px(12.))
                    .rounded(px(9.))
                    .bg(c(p.accent_soft))
                    .border_1()
                    .border_color(c(p.accent_border))
                    .v_flex()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_sm()
                            .font_bold()
                            .text_color(c(p.accent))
                            .child(icon_label(
                                "sparkles",
                                15.0,
                                p.accent,
                                format!("欢迎使用 CartridgeFlow 客户运行台 v{}", bootstrap::APP_VERSION),
                                6.0,
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ink_secondary))
                            .child("3 步完成初始化：本地工作区已自动就绪，导入卡带包并配好密钥即可开启 24h 自动值班产线。"),
                    ),
            )
            // 步骤 1：本地工作区与示范卡带
            .child(
                div()
                    .p(px(11.))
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
                            .flex_1()
                            .min_w_0()
                            .v_flex()
                            .gap(px(3.))
                            .child(div().text_xs().font_bold().text_color(c(p.ink)).child("1. 本地工作区与卡带库已就绪"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_muted))
                                    .child(format!("数据目录：{data_dir} · 当前已载入 {cards_cnt} 张卡带")),
                            ),
                    )
                    .child(
                        Button::new("ob-open-dir")
                            .xsmall()
                            .ghost()
                            .label("打开目录")
                            .on_click(cx.listener(move |_, _, _, _| {
                                open_file_in_os(&bootstrap::clean_path_str(&data_dir_open));
                            })),
                    ),
            )
            // 步骤 2：API 密钥核验
            .child(
                div()
                    .p(px(11.))
                    .rounded(px(8.))
                    .bg(c(if env_ok { p.ok_soft } else { p.warn_soft }))
                    .border_1()
                    .border_color(c(if env_ok { p.ok_border } else { p.warn_border }))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .v_flex()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_bold()
                                    .text_color(c(if env_ok { p.ok } else { p.warn }))
                                    .child(if env_ok {
                                        "2. 核心 API 密钥已检测通过"
                                    } else {
                                        "2. 配置大模型 API 密钥（可选，开箱示范卡带免密钥也能试跑）"
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_secondary))
                                    .child("密钥仅保存在本机，永不上传任何第三方服务器。"),
                            ),
                    )
                    .child(
                        Button::new("ob-env-keys")
                            .xsmall()
                            .primary()
                            .label(if env_ok { "查看密钥" } else { "去填密钥" })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.prefs.runtime_onboarding_done = true;
                                this.save_prefs();
                                this.open_env_health_modal(window, cx);
                            })),
                    ),
            )
            // 步骤 3：托盘守护 + 导入商业卡带包
            .child(
                div()
                    .p(px(11.))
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
                            .flex_1()
                            .min_w_0()
                            .v_flex()
                            .gap(px(3.))
                            .child(div().text_xs().font_bold().text_color(c(p.ink)).child("3. 导入卡带包或直接建房试跑"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ink_muted))
                                    .child("支持双击/导入 `.cfcard` 或 `.zip` 商业卡带包；关闭主窗口默认最小化到右下角系统托盘，保护值班产线不中断。"),
                            ),
                    )
                    .child(
                        Button::new("ob-import-now")
                            .xsmall()
                            .ghost()
                            .label("导入卡带包")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefs.runtime_onboarding_done = true;
                                this.save_prefs();
                                this.open_import_package_modal(cx);
                            })),
                    ),
            );

        let footer = div()
            .h_flex()
            .gap(px(8.))
            .child(
                Button::new("ob-create-room")
                    .small()
                    .ghost()
                    .label("+ 立即用示范卡带建房")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.prefs.runtime_onboarding_done = true;
                        this.save_prefs();
                        this.active_modal = RuntimeModal::CreateInstance;
                        this.rebuild_create_dynamic_inputs(window, cx);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("ob-start")
                    .small()
                    .primary()
                    .label("进入运行台")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.prefs.runtime_onboarding_done = true;
                        this.save_prefs();
                        this.active_modal = RuntimeModal::None;
                        cx.notify();
                    })),
            );

        self.modal_shell("首次使用引导 · 3 步开启自动化产线", 660.0, body, footer, cx)
    }

    fn render_import_package_modal(
        &self,
        preview: Option<PackageInspectPreview>,
        error: Option<String>,
        importing: bool,
        installed: Option<PackageImportOutcome>,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let mut body = div().v_flex().gap(px(12.));

        // 顶部选择按钮区
        body = body.child(
            div()
                .p(px(12.))
                .rounded(px(9.))
                .bg(c(p.surface_soft))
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
                        .child(div().text_xs().font_bold().text_color(c(p.ink)).child("选择交付卡带包（支持 .cfcard / .zip 或便携目录）"))
                        .child(div().text_xs().text_color(c(p.ink_muted)).child("自动防路径穿越安全校验、核验 card.json 与 sha256 摘要，安装后免重启立即热重载就绪。")),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .h_flex()
                        .gap(px(6.))
                        .child(
                            Button::new("imp-pick-file")
                                .small()
                                .primary()
                                .label("选 .cfcard / .zip 文件")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.prompt_import_package_path(false, cx);
                                })),
                        )
                        .child(
                            Button::new("imp-pick-dir")
                                .small()
                                .ghost()
                                .label("选便携目录")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.prompt_import_package_path(true, cx);
                                })),
                        ),
                ),
        );

        if importing {
            body = body.child(
                div()
                    .p(px(14.))
                    .rounded(px(8.))
                    .bg(c(p.accent_soft))
                    .border_1()
                    .border_color(c(p.accent_border))
                    .text_xs()
                    .font_semibold()
                    .text_color(c(p.accent))
                    .child("正在校验卡带规范、解包并热重载运行台目录，请稍候…"),
            );
        }

        if let Some(err) = error {
            body = body.child(
                div()
                    .p(px(12.))
                    .rounded(px(8.))
                    .bg(c(p.err_soft))
                    .border_1()
                    .border_color(c(p.err_border))
                    .text_xs()
                    .font_semibold()
                    .text_color(c(p.err))
                    .child(icon_label("triangle-alert", 13.0, p.err, err, 5.0)),
            );
        }

        let mut footer = div().h_flex().gap(px(8.));

        if let Some(prev) = preview {
            let src_confirm = prev.source_path.clone();
            let short_dig: String = prev.digest.chars().take(28).collect();
            body = body.child(
                div()
                    .p(px(12.))
                    .rounded(px(9.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.accent_border))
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
                                    .text_sm()
                                    .font_bold()
                                    .text_color(c(p.ink))
                                    .child(format!("{} ({})", prev.title, prev.card_id)),
                            )
                            .child(micro_icon_badge(
                                "shield-check",
                                format!("校验通过 · {short_dig}…"),
                                p.ok,
                                p.ok_soft,
                                p.ok_border,
                            )),
                    )
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .child(micro_badge(format!("{} 个执行步骤", prev.step_count), p.ink_secondary, p.rail, p.border))
                            .child(micro_badge(format!("{} 个可调插槽", prev.input_count), p.accent, p.accent_soft, p.accent_border))
                            .child(micro_badge(format!("{} 套内置预设", prev.preset_count), p.ink_secondary, p.rail, p.border))
                            .child(micro_badge(format!("共 {} 个文件", prev.file_count), p.ink_muted, p.rail, p.border)),
                    )
                    .when(prev.will_overwrite, |d| {
                        d.child(
                            div()
                                .p(px(8.))
                                .rounded(px(6.))
                                .bg(c(p.warn_soft))
                                .border_1()
                                .border_color(c(p.warn_border))
                                .text_xs()
                                .text_color(c(p.warn))
                                .child("提示：本运行台已安装同 ID 卡带，确认导入将升级覆盖其核心配方文件（保留你已沉淀的产出数据）。"),
                        )
                    })
                    .when(!prev.env_key_hints.is_empty(), |d| {
                        d.child(
                            div()
                                .v_flex()
                                .gap(px(4.))
                                .child(div().text_xs().font_semibold().text_color(c(p.ink_secondary)).child("检测到该卡带可能用到的环境密钥："))
                                .child(div().flex().flex_wrap().gap(px(4.)).children(
                                    prev.env_key_hints.iter().map(|k| {
                                        micro_badge(k.clone(), p.info, p.info_soft, p.border)
                                    }),
                                )),
                        )
                    }),
            );
            footer = footer.child(
                Button::new("imp-confirm-install")
                    .small()
                    .primary()
                    .label(if prev.will_overwrite { "确认升级并热重载" } else { "确认安装到卡带库" })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.confirm_import_package(src_confirm.clone(), cx);
                    })),
            );
        }

        if let Some(done) = installed {
            let cid_create = done.card_id.clone();
            let dir_open = done.installed_dir.clone();
            body = body.child(
                div()
                    .p(px(12.))
                    .rounded(px(9.))
                    .bg(c(p.ok_soft))
                    .border_1()
                    .border_color(c(p.ok_border))
                    .v_flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_sm()
                            .font_bold()
                            .text_color(c(p.ok))
                            .child(icon_label(
                                "circle-check",
                                15.0,
                                p.ok,
                                format!("卡带「{}」已安装就绪（共 {} 个文件）", done.title, done.file_count),
                                6.0,
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ink_secondary))
                            .child(format!("安装目录：{}", bootstrap::clean_path_str(&done.installed_dir))),
                    ),
            );
            footer = footer
                .child(
                    Button::new("imp-open-installed")
                        .small()
                        .ghost()
                        .label("打开卡带目录")
                        .on_click(cx.listener(move |_, _, _, _| {
                            open_file_in_os(&bootstrap::clean_path_str(&dir_open));
                        })),
                )
                .child(
                    Button::new("imp-create-now")
                        .small()
                        .primary()
                        .label("立即以此卡带建房")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(idx) = this
                                .catalog_cards
                                .iter()
                                .position(|c| c["id"].as_str() == Some(cid_create.as_str()))
                            {
                                this.create_card_idx = idx;
                            }
                            this.active_modal = RuntimeModal::CreateInstance;
                            this.rebuild_create_dynamic_inputs(window, cx);
                            cx.notify();
                        })),
                );
        }

        footer = footer.child(
            Button::new("imp-close")
                .small()
                .ghost()
                .label("关闭")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.active_modal = RuntimeModal::None;
                    cx.notify();
                })),
        );

        self.modal_shell("导入商业卡带包 (.cfcard / .zip)", 680.0, body, footer, cx)
    }

    fn render_theme_modal(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let autostart_on = win_shell::is_windows_autostart_enabled("CartridgeFlowRuntime");
        let tray_close = self.prefs.runtime_minimize_to_tray;
        let data_dir = bootstrap::default_app_data_root();
        let data_dir_str = bootstrap::clean_path_str(&data_dir);

        let body = div()
            .v_flex()
            .gap(px(14.))
            .child(div().text_xs().font_semibold().text_color(c(p.ink)).child("界面主题"))
            .child(div().h_flex().gap(px(10.)).children(
                [CfThemeVariant::Warm, CfThemeVariant::Pure, CfThemeVariant::Dark]
                    .into_iter()
                    .map(|v| {
                        let act = self.theme == v;
                        let vp = crate::theme::palette(v);
                        div()
                            .id(SharedString::from(format!("th-{v:?}")))
                            .flex_1()
                            .cursor_pointer()
                            .p(px(12.))
                            .rounded(px(10.))
                            .bg(c(if act { p.accent_soft } else { p.rail }))
                            .border_1()
                            .border_color(c(if act { p.accent } else { p.border }))
                            .v_flex()
                            .gap(px(8.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.switch_theme(v, cx);
                            }))
                            .child(
                                div()
                                    .h(px(36.))
                                    .rounded(px(6.))
                                    .bg(c(vp.page))
                                    .border_1()
                                    .border_color(c(vp.border))
                                    .h_flex()
                                    .p(px(5.))
                                    .gap(px(5.))
                                    .child(div().w(px(28.)).h_full().rounded(px(3.)).bg(c(vp.rail)))
                                    .child(div().flex_1().h_full().rounded(px(3.)).bg(c(vp.surface))),
                            )
                            .child(div().text_xs().font_semibold().child(v.label()))
                    }),
            ))
            // 系统托盘与开机值班设置
            .child(
                div()
                    .pt(px(10.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(8.))
                    .child(div().text_xs().font_semibold().text_color(c(p.ink)).child("后台守护与系统行为"))
                    .child(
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
                                    .v_flex()
                                    .gap(px(2.))
                                    .child(div().text_xs().font_semibold().text_color(c(p.ink)).child("关闭主窗口时最小化到系统托盘"))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child("防止误点右上角 × 中断 24h 定时值班产线（右键托盘图标可彻底退出）")),
                            )
                            .child(
                                Button::new("th-toggle-tray-close")
                                    .xsmall()
                                    .ghost()
                                    .label(if tray_close { "已开启（推荐）" } else { "已关闭" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.prefs.runtime_minimize_to_tray = !this.prefs.runtime_minimize_to_tray;
                                        this.minimize_to_tray_flag
                                            .store(this.prefs.runtime_minimize_to_tray, Ordering::Relaxed);
                                        this.save_prefs();
                                        this.set_toast(
                                            if this.prefs.runtime_minimize_to_tray {
                                                "已开启：关闭窗口时自动收进系统托盘守护产线"
                                            } else {
                                                "已关闭：点击窗口 × 将直接退出运行台"
                                            },
                                            cx,
                                        );
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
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
                                    .v_flex()
                                    .gap(px(2.))
                                    .child(div().text_xs().font_semibold().text_color(c(p.ink)).child("Windows 开机自动启动客户运行台"))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child("写入当前用户启动项（免管理员权限），电脑开机后自动恢复巡航")),
                            )
                            .child(
                                Button::new("th-toggle-autostart")
                                    .xsmall()
                                    .ghost()
                                    .label(if autostart_on { "已开启" } else { "未开启" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        match win_shell::set_windows_autostart("CartridgeFlowRuntime", !autostart_on) {
                                            Ok(()) => this.set_toast(
                                                if !autostart_on {
                                                    "已开启开机自动启动"
                                                } else {
                                                    "已关闭开机自动启动"
                                                },
                                                cx,
                                            ),
                                            Err(err) => {
                                                this.action_error = Some(err);
                                            }
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            // 关于与诊断日志包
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
                            .child(div().text_xs().font_semibold().text_color(c(p.ink)).child("关于与售后诊断"))
                            .child(micro_badge(
                                format!("CartridgeFlow Runtime v{}", bootstrap::APP_VERSION),
                                p.ink_secondary,
                                p.rail,
                                p.border,
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ink_muted))
                            .child(format!("数据目录：{data_dir_str}")),
                    )
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .child(
                                Button::new("th-open-data")
                                    .xsmall()
                                    .ghost()
                                    .label("打开数据目录")
                                    .on_click(cx.listener(move |_, _, _, _| {
                                        open_file_in_os(&bootstrap::clean_path_str(&data_dir));
                                    })),
                            )
                            .child(
                                Button::new("th-replay-onboarding")
                                    .xsmall()
                                    .ghost()
                                    .label("查看首次使用引导")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_modal = RuntimeModal::Onboarding;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("th-export-diag")
                                    .xsmall()
                                    .ghost()
                                    .label("导出脱敏诊断报告")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.export_diagnostics_bundle(cx);
                                    })),
                            )
                            .child(
                                Button::new("th-force-quit")
                                    .xsmall()
                                    .danger()
                                    .label("彻底退出运行台")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.request_force_quit(cx);
                                    })),
                            ),
                    ),
            );

        let footer = div().child(
            Button::new("th-done")
                .small()
                .primary()
                .label("完成")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.active_modal = RuntimeModal::None;
                    cx.notify();
                })),
        );

        self.modal_shell("外观、托盘守护与诊断", 600.0, body, footer, cx)
    }

    fn render_lightbox_modal(&self, title: String, path: String, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let p_dir = path.clone();
        let p_open = path.clone();
        let body = div()
            .w_full()
            .h(px(620.))
            .rounded(px(8.))
            .bg(c(p.gallery_frame))
            .p(px(10.))
            .flex()
            .items_center()
            .justify_center()
            .child(img(PathBuf::from(&path)).w_full().h_full().object_fit(ObjectFit::Contain));

        let footer = div()
            .h_flex()
            .gap(px(8.))
            .child(
                Button::new("lb-open-os")
                    .small()
                    .ghost()
                    .label("外部打开")
                    .on_click(move |_, _, _| open_file_in_os(&p_open)),
            )
            .child(
                Button::new("lb-open-dir")
                    .small()
                    .ghost()
                    .label("打开所在目录")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.reveal_round_media(p_dir.clone(), cx);
                    })),
            )
            .child(
                Button::new("lb-close")
                    .small()
                    .primary()
                    .label("关闭")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_modal = RuntimeModal::None;
                        cx.notify();
                    })),
            );

        self.modal_shell(title, 1120.0, body, footer, cx)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_material_preview_modal(
        &self,
        card_id: String,
        input_key: String,
        for_create: bool,
        title: String,
        subtitle: String,
        active_rel: String,
        content: String,
        datastore_summary: Option<String>,
        available_files: Vec<Value>,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let content_copy = content.clone();
        let is_json = active_rel.to_ascii_lowercase().ends_with(".json");

        let mut body = div()
            .v_flex()
            .gap(px(10.))
            .when_some(datastore_summary, |d, ds| {
                d.child(
                    div()
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(c(p.ok_soft))
                        .border_1()
                        .border_color(c(p.ok_border))
                        .text_xs()
                        .font_semibold()
                        .text_color(c(p.ok))
                        .child(ds),
                )
            })
            .child(div().text_xs().text_color(c(p.ink_muted)).child(format!("当前参数值：{subtitle}")));

        let preview_el = if is_json {
            selectable_code_block("mp-code-view", "json", &content)
        } else {
            selectable_markdown("mp-md-view", content)
        };

        if available_files.is_empty() {
            body = body.child(
                div()
                    .p(px(12.))
                    .rounded(px(8.))
                    .bg(c(p.rail))
                    .border_1()
                    .border_color(c(p.border))
                    .child(preview_el),
            );
        } else {
            body = body.child(
                div()
                    .h_flex()
                    .gap(px(12.))
                    .h(px(440.))
                    .child(
                        div()
                            .w(px(260.))
                            .h_full()
                            .v_flex()
                            .gap(px(5.))
                            .children(available_files.into_iter().enumerate().map(|(fi, f)| {
                                let rel = f["rel_path"]
                                    .as_str()
                                    .or_else(|| f["path"].as_str())
                                    .or_else(|| f.as_str())
                                    .unwrap_or("")
                                    .to_owned();
                                let lbl = f["title"]
                                    .as_str()
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or(&rel)
                                    .to_owned();
                                let act = rel == active_rel;
                                let cid_c = card_id.clone();
                                let rel_c = rel.clone();
                                div()
                                    .id(SharedString::from(format!("mp-f-{fi}")))
                                    .cursor_pointer()
                                    .p(px(8.))
                                    .rounded(px(7.))
                                    .bg(c(if act { p.accent_soft } else { p.rail }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else { p.border }))
                                    .v_flex()
                                    .gap(px(2.))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.load_material_preview_file(cid_c.clone(), rel_c.clone(), cx);
                                    }))
                                    .child(div().text_xs().font_semibold().text_color(c(if act { p.accent } else { p.ink })).child(lbl))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child(rel))
                            }))
                            .overflow_y_scrollbar(),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .p(px(12.))
                            .rounded(px(8.))
                            .bg(c(p.rail))
                            .border_1()
                            .border_color(c(p.border))
                            .child(preview_el)
                            .overflow_y_scrollbar(),
                    ),
            );
        }

        let mut footer = div().h_flex().gap(px(8.)).child(
            Button::new("mp-copy")
                .small()
                .ghost()
                .label("复制内容")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.copy_to_clipboard(content_copy.clone(), "原料预览内容", cx);
                })),
        );
        if !active_rel.is_empty() {
            let ik = input_key.clone();
            let ar = active_rel.clone();
            footer = footer.child(
                Button::new("mp-apply")
                    .small()
                    .primary()
                    .label("✓ 选用此文件填入参数")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.apply_material_preview_selection(ik.clone(), ar.clone(), for_create, window, cx);
                    })),
            );
        }
        footer = footer.child(
            Button::new("mp-close")
                .small()
                .ghost()
                .label("关闭")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.active_modal = RuntimeModal::None;
                    cx.notify();
                })),
        );
        self.modal_shell(title, 880.0, body, footer, cx)
    }
}
