//! 1:1 严格对齐 `运行台.zip/src/components/Modals.tsx` 统一 Obsidian 弹窗体系，并全量绑定真实后端字段：
//! - 新建房间：名称 + 卡带单选表 + 真实场景预设一键填入 + 定时/每日/手动排程 + 下游联动 + 全量初始参数（带中文标签、枚举芯片、原料快览）
//! - 运行环境：真实 `configured` / `masked` / `source` / `usage` / `清空` + 本机多媒体与实拍工具 `tools` 状态
//! - 管家引擎：精确使用 `"api_direct"` / `"agent_driver"` 模式 + 服务商预设 + 已探测外部驱动列表
//! - 导入卡带 / 外观主题 / 图片灯箱 / 原料快览 / 首次引导

use crate::runtime_app::RuntimeDeskApp;
use crate::runtime_app::state::*;
use crate::theme::{CfThemeVariant, c};
use crate::ui_kit::{btn_mono, btn_outline, dot, field_label, toggle_pill};
use crate::widgets::{lucide_icon, selectable_markdown};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::StyledExt;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ObjectFit,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage as _, Window, div,
    img, px, rgba,
};
use serde_json::Value;
use std::path::PathBuf;

impl RuntimeDeskApp {
    fn rt_modal_shell(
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
            .id("rt-modal-scrim")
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
                    this.active_modal = RuntimeModal::None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("rt-modal-card")
                    .w(px(width))
                    .max_h(px(760.))
                    .rounded(px(14.))
                    .bg(c(p.rail))
                    .border_1()
                    .border_color(c(p.border_strong))
                    .overflow_hidden()
                    .v_flex()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
                            .gap(px(12.))
                            .child(
                                div()
                                    .min_w_0()
                                    .v_flex()
                                    .child(div().text_size(px(15.)).font_semibold().text_color(c(p.ink)).child(title.into()))
                                    .when_some(subtitle, |d, sub| {
                                        d.child(div().mt(px(3.)).text_size(px(12.)).text_color(c(p.ink_muted)).child(sub))
                                    }),
                            )
                            .child(
                                div()
                                    .id("rt-modal-close-x")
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
                    .child(div().flex_1().min_h_0().v_flex().child(body))
                    .when_some(footer, |d, f| {
                        d.child(
                            div()
                                .flex_shrink_0()
                                .px(px(22.))
                                .py(px(14.))
                                .border_t_1()
                                .border_color(c(p.border))
                                .bg(c(p.surface))
                                .child(f),
                        )
                    }),
            )
            .into_any_element()
    }

    pub fn render_active_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let modal = self.active_modal.clone();
        match modal {
            RuntimeModal::None => div().into_any_element(),
            RuntimeModal::OpsControl => {
                let card = self.render_ops_control_modal(cx);
                div()
                    .id("rt-ops-scrim")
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
                            this.active_modal = RuntimeModal::None;
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .id("rt-ops-stop")
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(card),
                    )
                    .into_any_element()
            }
            RuntimeModal::CreateInstance => self.render_create_modal(window, cx),
            RuntimeModal::EnvHealth => self.render_env_modal(window, cx),
            RuntimeModal::ImportPackage {
                preview,
                error,
                importing,
                installed,
            } => self.render_import_modal(preview, error, importing, installed, cx),
            RuntimeModal::ThemeSettings => self.render_theme_modal(cx),
            RuntimeModal::StewardEngine => self.render_steward_engine_modal(cx),
            RuntimeModal::Onboarding => self.render_onboarding_modal(cx),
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
        }
    }

    /// 1:1 对齐 `Modals.tsx` `NewRoomModal`（完整接入预设、排程、下游联动与全量中文参数）
    fn render_create_modal(&self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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

        let mut content = div()
            .p(px(22.))
            .v_flex()
            .gap(px(16.))
            .child(
                div()
                    .v_flex()
                    .gap(px(6.))
                    .child(field_label("房间名称", p))
                    .child(Input::new(&self.create_name_input)),
            )
            .child(
                div()
                    .v_flex()
                    .gap(px(6.))
                    .child(field_label("选择卡带", p))
                    .child(
                        div()
                            .rounded(px(10.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .overflow_hidden()
                            .v_flex()
                            .children(self.catalog_cards.iter().enumerate().map(|(ci, card)| {
                                let cid = card["id"].as_str().unwrap_or("").to_owned();
                                let ttl = card["title"].as_str().unwrap_or(&cid).to_owned();
                                let desc = card["description"].as_str().unwrap_or("自动化产线卡带").to_owned();
                                let act = ci == self.create_card_idx;
                                div()
                                    .id(SharedString::from(format!("cr-card-{ci}")))
                                    .cursor_pointer()
                                    .min_h(px(52.))
                                    .px(px(14.))
                                    .py(px(10.))
                                    .when(ci > 0, |d| d.border_t_1().border_color(c(p.border)))
                                    .bg(c(if act { p.surface_soft } else { p.surface }))
                                    .h_flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.create_card_idx = ci;
                                        this.rebuild_create_dynamic_inputs(window, cx);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .w(px(16.))
                                            .h(px(16.))
                                            .rounded_full()
                                            .border_1()
                                            .border_color(c(if act { p.ink } else { p.border_strong }))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .when(act, |d| d.child(div().w(px(8.)).h(px(8.)).rounded_full().bg(c(p.ink)))),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .v_flex()
                                            .child(div().truncate().text_size(px(13.)).font_medium().text_color(c(p.ink)).child(ttl))
                                            .child(div().truncate().text_size(px(11.5)).text_color(c(p.ink_muted)).child(desc)),
                                    )
                            })),
                    ),
            );

        // 场景预设一键填入
        if !presets.is_empty() {
            content = content.child(
                div()
                    .v_flex()
                    .gap(px(6.))
                    .child(field_label("场景预设（一键填入参数）", p))
                    .child(div().flex().flex_wrap().gap(px(6.)).children(
                        presets.into_iter().enumerate().map(|(pi, pr)| {
                            let pid = pr["id"].as_str().unwrap_or("").to_owned();
                            let pname = pr["name"].as_str().unwrap_or(&pid).to_owned();
                            let act = pid == self.create_selected_preset_id;
                            div()
                                .id(SharedString::from(format!("cpreset-{pi}")))
                                .cursor_pointer()
                                .px(px(10.))
                                .py(px(5.))
                                .rounded(px(6.))
                                .bg(c(if act { p.surface_soft } else { p.surface }))
                                .border_1()
                                .border_color(c(if act { p.ink } else { p.border }))
                                .text_size(px(12.))
                                .font_medium()
                                .text_color(c(if act { p.ink } else { p.ink_secondary }))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.apply_preset_to_create(&pr, window, cx);
                                }))
                                .child(pname)
                        }),
                    )),
            );
        }

        // 运行节奏（一键预设芯片，无手填参数框）
        let cur_interval: u64 = self
            .create_interval_input
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or(3600);
        let cur_daily = self.create_daily_input.read(cx).value().trim().to_owned();
        let create_sched_presets: [(&str, &str, u64, &str); 7] = [
            ("手动触发", "manual", 0, ""),
            ("每 15 分钟", "interval", 900, ""),
            ("每 1 小时", "interval", 3600, ""),
            ("每 6 小时", "interval", 21600, ""),
            ("每 24 小时", "interval", 86400, ""),
            ("每日 08:00", "daily_at", 0, "08:00"),
            ("每日 20:00", "daily_at", 0, "20:00"),
        ];
        content = content.child(
            div()
                .v_flex()
                .gap(px(8.))
                .child(field_label("运行排程（一键选择）", p))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(create_sched_presets.into_iter().enumerate().map(
                            |(pi, (lbl, k, secs, dt))| {
                                let act = self.create_trigger_kind == k
                                    && ((k == "manual")
                                        || (k == "interval" && cur_interval == secs)
                                        || (k == "daily_at" && cur_daily == dt));
                                let k_s = k.to_owned();
                                let dt_s = dt.to_owned();
                                div()
                                    .id(SharedString::from(format!("ctrig-preset-{pi}")))
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(6.))
                                    .bg(c(if act { p.accent_soft } else { p.surface }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else { p.border }))
                                    .text_size(px(12.))
                                    .font_medium()
                                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.create_trigger_kind = k_s.clone();
                                        if secs > 0 {
                                            this.create_interval_input.update(cx, |inp, cx| {
                                                inp.set_value(secs.to_string(), window, cx);
                                            });
                                        }
                                        if !dt_s.is_empty() {
                                            this.create_daily_input.update(cx, |inp, cx| {
                                                inp.set_value(dt_s.clone(), window, cx);
                                            });
                                        }
                                        cx.notify();
                                    }))
                                    .child(lbl)
                            },
                        )),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(c(p.ink_muted))
                        .child("如需更细的定时周期或轮次限制，创建后可直接吩咐房间管家调整。"),
                ),
        );

        // 初始参数（枚举芯片一键选择 + 原料快览，禁止手填输入框）
        if !self.create_input_order.is_empty() {
            let mut params_box = div()
                .v_flex()
                .gap(px(10.))
                .child(field_label("卡带初始参数（点选生效，其余默认由管家代调）", p));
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
                let display_val = choices
                    .iter()
                    .find(|(v, _)| v == &cur_val)
                    .map(|(_, cl)| cl.clone())
                    .unwrap_or_else(|| {
                        if cur_val.trim().is_empty() {
                            "使用默认配置".into()
                        } else {
                            cur_val.clone()
                        }
                    });
                let cid_p = card_id.clone();
                let key_p = k.clone();
                let val_p = cur_val.clone();
                let ent_c = ent.clone();
                params_box = params_box.child(
                    div()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(c(p.border))
                        .bg(c(p.surface))
                        .px(px(12.))
                        .py(px(10.))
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
                                        .min_w_0()
                                        .flex_1()
                                        .h_flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_size(px(12.))
                                                .font_medium()
                                                .text_color(c(p.ink))
                                                .child(lbl),
                                        )
                                        .when(choices.is_empty(), |d| {
                                            d.child(
                                                div()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_size(px(11.5))
                                                    .text_color(c(p.ink_muted))
                                                    .child(display_val),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("cprev-{k}")))
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .text_size(px(11.5))
                                        .text_color(c(p.accent))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.preview_input_material_for_card(
                                                cid_p.clone(),
                                                key_p.clone(),
                                                val_p.clone(),
                                                true,
                                                cx,
                                            );
                                        }))
                                        .child("原料快览"),
                                ),
                        )
                        .when(!choices.is_empty(), |d| {
                            d.child(div().flex().flex_wrap().gap(px(5.)).children(
                                choices.into_iter().enumerate().map(move |(ci, (val, clbl))| {
                                    let sel = val == cur_val;
                                    let eb = ent_c.clone();
                                    div()
                                        .id(SharedString::from(format!("cch-{k}-{ci}")))
                                        .cursor_pointer()
                                        .px(px(8.))
                                        .py(px(3.))
                                        .rounded(px(5.))
                                        .bg(c(if sel { p.accent_soft } else { p.recess }))
                                        .border_1()
                                        .border_color(c(if sel { p.accent_border } else { p.border }))
                                        .text_size(px(11.5))
                                        .text_color(c(if sel { p.accent } else { p.ink_secondary }))
                                        .on_click(move |_, window, cx| {
                                            eb.update(cx, |s, cx| s.set_value(val.clone(), window, cx));
                                        })
                                        .child(clbl)
                                }),
                            ))
                        }),
                );
            }
            content = content.child(params_box);
        }

        let body = div()
            .h(px(540.))
            .child(div().size_full().child(content).overflow_y_scrollbar())
            .into_any_element();

        let footer = div()
            .w_full()
            .h_flex()
            .justify_end()
            .gap(px(8.))
            .child(
                div()
                    .id("cr-cancel")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_modal = RuntimeModal::None;
                        cx.notify();
                    }))
                    .child(btn_outline(None, "取消", p).h(px(32.))),
            )
            .child(
                div()
                    .id("cr-submit")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.submit_create_instance(window, cx);
                    }))
                    .child(btn_mono(None, "创建房间", p).h(px(32.))),
            );

        self.rt_modal_shell(
            640.0,
            "新建房间",
            Some("选择一张卡带，房间会按它的流程定时运行".into()),
            body,
            Some(footer),
            cx,
        )
    }

    /// 1:1 对齐 `Modals.tsx` `EnvModal`（严格读取 `configured` / `masked` / `source` / `usage` 与 `tools`）
    fn render_env_modal(&self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let keys = self
            .env_health
            .as_ref()
            .and_then(|h| h["keys"].as_array())
            .cloned()
            .unwrap_or_default();
        let tools = self
            .env_health
            .as_ref()
            .and_then(|h| h["tools"].as_array())
            .cloned()
            .unwrap_or_default();

        let content = div()
            .p(px(22.))
            .v_flex()
            .gap(px(16.))
            .child(
                div()
                    .v_flex()
                    .gap(px(8.))
                    .child(field_label("API 密钥（保存后立即写入 local.env）", p))
                    .child(
                        div()
                            .rounded(px(10.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .overflow_hidden()
                            .v_flex()
                            .children(keys.iter().enumerate().map(|(ki, item)| {
                                let kid = item["id"].as_str().unwrap_or("").to_owned();
                                let lbl = item["label"].as_str().unwrap_or(&kid).to_owned();
                                let usage = item["usage"].as_str().unwrap_or("").to_owned();
                                let masked = item["masked"].as_str().unwrap_or("").to_owned();
                                let source = item["source"].as_str().unwrap_or("").to_owned();
                                let configured = item["configured"].as_bool().unwrap_or(false);
                                let id_clr = kid.clone();
                                let ent = self.env_key_inputs.get(&kid);
                                div()
                                    .px(px(16.))
                                    .py(px(12.))
                                    .when(ki > 0, |d| d.border_t_1().border_color(c(p.border)))
                                    .v_flex()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .child(dot(if configured { p.ok } else { p.warn }))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .v_flex()
                                                    .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child(lbl))
                                                    .when(!usage.is_empty(), |x| {
                                                        x.child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child(usage))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(c(if configured { p.ok } else { p.warn }))
                                                    .child(if configured {
                                                        if masked.is_empty() {
                                                            format!("已就绪 · {source}")
                                                        } else {
                                                            format!("{masked} · {source}")
                                                        }
                                                    } else {
                                                        "待配置".into()
                                                    }),
                                            )
                                            .when(configured, |d| {
                                                d.child(
                                                    div()
                                                        .id(SharedString::from(format!("eh-clr-{ki}")))
                                                        .cursor_pointer()
                                                        .text_size(px(11.5))
                                                        .text_color(c(p.ink_muted))
                                                        .on_click(cx.listener(move |this, _, window, cx| {
                                                            this.save_env_keys(Some(id_clr.clone()), window, cx);
                                                        }))
                                                        .child("清空"),
                                                )
                                            }),
                                    )
                                    .when_some(ent, |d, e| d.child(Input::new(e)))
                            })),
                    ),
            )
            .when(!tools.is_empty(), |d| {
                d.child(
                    div()
                        .v_flex()
                        .gap(px(8.))
                        .child(field_label("本机依赖与多媒体组件", p))
                        .child(
                            div()
                                .rounded(px(10.))
                                .border_1()
                                .border_color(c(p.border))
                                .bg(c(p.surface))
                                .overflow_hidden()
                                .v_flex()
                                .children(tools.iter().enumerate().map(|(ti, t)| {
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
                                    let det = t["detail"].as_str().unwrap_or("").to_owned();
                                    div()
                                        .h(px(44.))
                                        .px(px(16.))
                                        .when(ti > 0, |x| x.border_t_1().border_color(c(p.border)))
                                        .h_flex()
                                        .items_center()
                                        .gap(px(10.))
                                        .child(dot(if ok { p.ok } else { p.warn }))
                                        .child(div().flex_1().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child(name))
                                        .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child(det))
                                        .child(
                                            div()
                                                .w(px(48.))
                                                .flex()
                                                .justify_end()
                                                .text_size(px(11.5))
                                                .text_color(c(if ok { p.ok } else { p.warn }))
                                                .child(if ok { "已就绪" } else { "缺失" }),
                                        )
                                })),
                        ),
                )
            })
            .when_some(self.env_status_note.clone(), |d, note| {
                d.child(div().text_size(px(12.)).text_color(c(p.accent)).child(note))
            });

        let body = div()
            .h(px(500.))
            .child(div().size_full().child(content).overflow_y_scrollbar())
            .into_any_element();

        let footer = div()
            .w_full()
            .h_flex()
            .justify_between()
            .child(
                div()
                    .id("env-recheck")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_env_health_modal(window, cx);
                    }))
                    .child(btn_outline(Some("refresh-cw"), "立即检查", p).h(px(30.))),
            )
            .child(
                div()
                    .id("env-save-keys")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.save_env_keys(None, window, cx);
                    }))
                    .child(btn_mono(Some("check"), "保存密钥", p).h(px(30.))),
            );

        self.rt_modal_shell(
            600.0,
            "运行环境",
            Some("密钥与依赖服务的健康状态，每 5 分钟自动检查一次".into()),
            body,
            Some(footer),
            cx,
        )
    }

    fn render_import_modal(
        &self,
        preview: Option<crate::pkg_archive::PackageInspectPreview>,
        error: Option<String>,
        importing: bool,
        installed: Option<crate::pkg_archive::PackageImportOutcome>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let body = div()
            .p(px(22.))
            .v_flex()
            .gap(px(14.))
            .child(
                div()
                    .id("imp-dropzone")
                    .cursor_pointer()
                    .h(px(156.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(c(p.border_strong))
                    .bg(c(p.recess))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.prompt_import_package_path(false, cx);
                    }))
                    .child(lucide_icon("upload", 20.0, p.ink_muted))
                    .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink_secondary)).child("点击选择 .cfcard / .zip 卡带包"))
                    .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child("支持单文件卡带包，导入不影响正在值班的房间")),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .child(
                        div()
                            .id("imp-pick-dir")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prompt_import_package_path(true, cx);
                            }))
                            .child(btn_outline(Some("folder-open"), "或选择卡带文件夹", p).h(px(28.)).text_size(px(12.))),
                    ),
            )
            .when_some(error, |d, err| {
                d.child(
                    div()
                        .rounded(px(8.))
                        .bg(c(p.err_soft))
                        .border_1()
                        .border_color(c(p.err_border))
                        .p(px(10.))
                        .text_size(px(12.))
                        .text_color(c(p.err))
                        .child(err),
                )
            })
            .when_some(preview.clone(), |d, prev| {
                let src = prev.source_path.clone();
                d.child(
                    div()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(c(p.border))
                        .bg(c(p.surface))
                        .p(px(14.))
                        .v_flex()
                        .gap(px(8.))
                        .child(div().text_size(px(13.)).font_semibold().text_color(c(p.ink)).child(format!("{} ({})", prev.title, prev.card_id)))
                        .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child(format!("共 {} 步 · 来源：{}", prev.step_count, prev.source_path.display())))
                        .child(
                            div()
                                .id("imp-confirm")
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !importing {
                                        this.confirm_import_package(src.clone(), cx);
                                    }
                                }))
                                .child(btn_mono(Some("check"), if importing { "导入中…" } else { "确认导入到运行台" }, p).w_full().h(px(32.))),
                        ),
                )
            })
            .when_some(installed, |d, out| {
                d.child(
                    div()
                        .rounded(px(8.))
                        .bg(c(p.ok_soft))
                        .border_1()
                        .border_color(c(p.ok_border))
                        .p(px(12.))
                        .text_size(px(12.5))
                        .text_color(c(p.ok))
                        .child(format!("已成功导入「{}」({})", out.title, out.card_id)),
                )
            })
            .into_any_element();

        self.rt_modal_shell(
            520.0,
            "导入卡带",
            Some("卡带可热插拔，导入后不影响正在值班的房间".into()),
            body,
            None,
            cx,
        )
    }

    fn render_theme_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let body = div()
            .p(px(22.))
            .v_flex()
            .gap(px(18.))
            .child(
                div()
                    .v_flex()
                    .gap(px(8.))
                    .child(field_label("外观主题", p))
                    .child(div().h_flex().gap(px(8.)).children(
                        [CfThemeVariant::Dark, CfThemeVariant::Pure, CfThemeVariant::Warm]
                            .into_iter()
                            .map(|v| {
                                let act = self.theme == v;
                                div()
                                    .id(SharedString::from(format!("rth-{v:?}")))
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
            )
            .child(
                div()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(c(p.border))
                    .bg(c(p.surface))
                    .px(px(16.))
                    .py(px(12.))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .v_flex()
                            .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child("关闭窗口自动收进系统托盘"))
                            .child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child("保障 24h 定时产线后台不中断")),
                    )
                    .child(
                        div()
                            .id("rth-tray-tog")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prefs.runtime_minimize_to_tray = !this.prefs.runtime_minimize_to_tray;
                                this.minimize_to_tray_flag.store(
                                    this.prefs.runtime_minimize_to_tray,
                                    std::sync::atomic::Ordering::Relaxed,
                                );
                                this.save_prefs();
                                cx.notify();
                            }))
                            .child(toggle_pill(self.prefs.runtime_minimize_to_tray, p)),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("rth-open-se")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_steward_engine_modal(window, cx);
                            }))
                            .child(btn_outline(Some("sparkles"), "配置 AI 管家引擎", p).h(px(30.))),
                    )
                    .child(
                        div()
                            .id("rth-export-diag")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_diagnostics_bundle(cx);
                            }))
                            .child(btn_outline(Some("copy"), "导出脱敏诊断包", p).h(px(30.))),
                    ),
            )
            .into_any_element();

        self.rt_modal_shell(540.0, "运行台设置", None, body, None, cx)
    }

    fn render_steward_engine_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let probed_drivers: Vec<Value> = self
            .steward_engine
            .as_ref()
            .and_then(|e| e["agent_drivers"].as_array())
            .cloned()
            .unwrap_or_default();

        let mut content = div()
            .p(px(22.))
            .v_flex()
            .gap(px(14.))
            .child(field_label("接入模式", p))
            .child(
                div()
                    .h_flex()
                    .gap(px(8.))
                    .children([("api_direct", "直连大模型 API（推荐）"), ("agent_driver", "本机外部 Agent 驱动")].into_iter().map(|(m, lbl)| {
                        let act = self.se_mode == m;
                        div()
                            .id(SharedString::from(format!("se-m-{m}")))
                            .flex_1()
                            .cursor_pointer()
                            .p(px(10.))
                            .rounded(px(8.))
                            .bg(c(if act { p.surface_soft } else { p.surface }))
                            .border_1()
                            .border_color(c(if act { p.ink } else { p.border }))
                            .text_size(px(12.5))
                            .font_medium()
                            .text_color(c(p.ink))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.se_mode = m.to_owned();
                                cx.notify();
                            }))
                            .child(lbl)
                    })),
            );

        if self.se_mode == "agent_driver" {
            let defaults = [
                ("antigravity", "Antigravity (agy)"),
                ("claude-code", "Claude Code"),
                ("codex", "OpenAI Codex"),
                ("gemini-cli", "Gemini CLI"),
                ("custom", "自定义外部命令"),
            ];
            content = content
                .child(field_label("选择本机外部 Agent 驱动", p))
                .child(div().flex().flex_wrap().gap(px(6.)).children(
                    defaults.into_iter().map(|(did, dname)| {
                        let avail = probed_drivers
                            .iter()
                            .find(|d| d["id"].as_str() == Some(did))
                            .and_then(|d| d["available"].as_bool())
                            .unwrap_or(did == "custom");
                        let act = self.se_agent_driver_id == did;
                        div()
                            .id(SharedString::from(format!("sedrv-{did}")))
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(6.))
                            .rounded(px(6.))
                            .bg(c(if act { p.surface_soft } else { p.surface }))
                            .border_1()
                            .border_color(c(if act { p.ink } else { p.border }))
                            .h_flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .text_color(c(p.ink))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.se_agent_driver_id = did.to_owned();
                                cx.notify();
                            }))
                            .child(dot(if avail { p.ok } else { p.ink_muted }))
                            .child(dname)
                    }),
                ));
            if self.se_agent_driver_id == "custom" {
                content = content
                    .child(field_label("自定义命令与参数", p))
                    .child(Input::new(&self.se_custom_cmd_input))
                    .child(Input::new(&self.se_custom_args_input));
            }
        } else {
            let prov_presets = [
                ("deepseek", "DeepSeek", "openai_chat", "https://api.deepseek.com/v1", "deepseek-chat"),
                ("openai", "OpenAI", "openai_chat", "https://api.openai.com/v1", "gpt-4o-mini"),
                ("anthropic", "Anthropic", "anthropic", "https://api.anthropic.com/v1", "claude-3-5-sonnet-latest"),
                ("ollama", "Ollama 本机", "openai_chat", "http://127.0.0.1:11434/v1", "qwen2.5:14b"),
            ];
            content = content
                .child(div().flex().flex_wrap().gap(px(6.)).children(prov_presets.into_iter().map(
                    |(pid, plbl, proto, url, model)| {
                        div()
                            .id(SharedString::from(format!("sepre-{pid}")))
                            .cursor_pointer()
                            .px(px(9.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border))
                            .text_size(px(11.5))
                            .text_color(c(p.ink_secondary))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.se_protocol = proto.to_owned();
                                this.se_provider_input.update(cx, |s, cx| s.set_value(plbl, window, cx));
                                this.se_base_url_input.update(cx, |s, cx| s.set_value(url, window, cx));
                                this.se_model_input.update(cx, |s, cx| s.set_value(model, window, cx));
                                cx.notify();
                            }))
                            .child(plbl)
                    },
                )))
                .child(field_label("服务商 / 接口地址 / 模型", p))
                .child(Input::new(&self.se_provider_input))
                .child(Input::new(&self.se_base_url_input))
                .child(Input::new(&self.se_model_input))
                .child(field_label("API Key", p))
                .child(Input::new(&self.se_api_key_input));
        }

        if let Some(ref note) = self.se_test_note {
            content = content.child(div().text_size(px(12.)).text_color(c(p.accent)).child(note.clone()));
        }

        let body = div()
            .h(px(460.))
            .child(div().size_full().child(content).overflow_y_scrollbar())
            .into_any_element();

        let footer = div()
            .w_full()
            .h_flex()
            .justify_between()
            .child(
                div()
                    .id("se-test-btn")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.test_steward_engine(cx);
                    }))
                    .child(btn_outline(None, "连通性测试", p).h(px(30.))),
            )
            .child(
                div()
                    .id("se-save-btn")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.save_steward_engine(cx);
                    }))
                    .child(btn_mono(Some("check"), "保存引擎", p).h(px(30.))),
            );

        self.rt_modal_shell(580.0, "AI 管家引擎", Some("供总控 AI 与本房管家使用".into()), body, Some(footer), cx)
    }

    fn render_onboarding_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let body = div()
            .p(px(24.))
            .v_flex()
            .gap(px(12.))
            .child(div().text_size(px(13.)).text_color(c(p.ink_secondary)).child("运行台支持 24h 自动巡航产线、实时燃料预算熔断、零停机热切换与关窗托盘驻留。"))
            .into_any_element();
        let footer = div()
            .w_full()
            .h_flex()
            .justify_end()
            .child(
                div()
                    .id("onb-start")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.prefs.runtime_onboarding_done = true;
                        this.save_prefs();
                        this.active_modal = RuntimeModal::None;
                        cx.notify();
                    }))
                    .child(btn_mono(None, "开始使用", p).h(px(30.))),
            );
        self.rt_modal_shell(480.0, "欢迎使用 CartridgeFlow 运行台", None, body, Some(footer), cx)
    }

    fn render_lightbox_modal(&self, title: String, path: String, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let p_open = path.clone();
        let body = div()
            .h(px(580.))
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
                    .id("lb-open-dir")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.reveal_round_media(p_open.clone(), cx);
                    }))
                    .child(btn_outline(Some("folder-open"), "在文件夹中显示", p).h(px(28.))),
            );
        self.rt_modal_shell(1000.0, title, None, body, Some(footer), cx)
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
    ) -> AnyElement {
        let p = self.p();
        let body = div()
            .h(px(480.))
            .p(px(18.))
            .v_flex()
            .gap(px(12.))
            .when_some(datastore_summary, |d, sum| {
                d.child(div().text_size(px(12.)).text_color(c(p.ink_secondary)).child(sum))
            })
            .when(!available_files.is_empty(), |d| {
                d.child(div().flex().flex_wrap().gap(px(6.)).children(
                    available_files.iter().take(12).enumerate().map(|(fi, f)| {
                        let rel = f["rel_path"].as_str().or_else(|| f["path"].as_str()).unwrap_or("").to_owned();
                        let act = rel == active_rel;
                        let cid = card_id.clone();
                        let rel_c = rel.clone();
                        div()
                            .id(SharedString::from(format!("mp-f-{fi}")))
                            .cursor_pointer()
                            .px(px(9.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(c(if act { p.surface_soft } else { p.surface }))
                            .border_1()
                            .border_color(c(if act { p.ink } else { p.border }))
                            .text_size(px(11.5))
                            .text_color(c(if act { p.ink } else { p.ink_secondary }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.load_material_preview_file(cid.clone(), rel_c.clone(), cx);
                            }))
                            .child(rel)
                    }),
                ))
            })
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
                            .p(px(14.))
                            .child(if active_rel.ends_with(".json") {
                                if let Ok(parsed) = serde_json::from_str::<Value>(&content) {
                                    crate::human_view::render_human_json_cards(
                                        "mp-human",
                                        &parsed,
                                        p,
                                        Some("该素材文件当前为空。"),
                                    )
                                    .into_any_element()
                                } else {
                                    selectable_markdown("mp-md-fallback", content)
                                }
                            } else {
                                selectable_markdown("mp-md", content)
                            })
                            .overflow_y_scrollbar(),
                    ),
            )
            .into_any_element();

        let active_apply = active_rel.clone();
        let footer = div()
            .w_full()
            .h_flex()
            .justify_end()
            .gap(px(8.))
            .when(!active_apply.is_empty(), |d| {
                d.child(
                    div()
                        .id("mp-apply-btn")
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.apply_material_preview_selection(
                                input_key.clone(),
                                active_apply.clone(),
                                for_create,
                                window,
                                cx,
                            );
                        }))
                        .child(btn_mono(Some("check"), "选定此素材", p).h(px(28.))),
                )
            });

        self.rt_modal_shell(760.0, title, Some(subtitle), body, Some(footer), cx)
    }
}
