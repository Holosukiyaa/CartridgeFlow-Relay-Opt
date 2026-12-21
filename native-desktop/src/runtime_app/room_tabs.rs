//! 房内分页 2（素材仓：6 状态筛选 + 搜库 + 策展 + 可选中 Markdown/JSON 预览）、分页 3（场景预设 + 有序参数热更新 + 下游联动选择器 + 看门狗 + 删除）、分页 4（准确异常日志筛选 + 三层权限边界）。

use crate::runtime_app::RuntimeDeskApp;
use crate::runtime_app::state::*;
use crate::theme::c;
use crate::widgets::{micro_badge, selectable_code_block, selectable_markdown};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, StyledExt};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, InteractiveElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, Window, div, px,
};
use serde_json::Value;

impl RuntimeDeskApp {
    /// 分页 2：素材仓（多仓切换 + 数据仓 6 筛选 Tab / 搜库 / 策展 + 文档仓搜索 / 预览与源码切换 / 复制）
    pub fn render_materials_tab(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let vaults = self.vault_summaries.clone();
        let vdetail = self.vault_detail.as_ref();
        let vkind = vdetail.and_then(|v| v["kind"].as_str()).unwrap_or("");
        let files = vdetail
            .and_then(|v| v["files"].as_array())
            .cloned()
            .unwrap_or_default();
        let ds_probe = vdetail.and_then(|v| v.get("datastore")).filter(|x| x.is_object());
        let db_items_all = ds_probe
            .and_then(|d| d["recent_items"].as_array())
            .cloned()
            .unwrap_or_default();
        let media_items = if vkind == "media_vault" {
            vdetail
                .and_then(|v| v["items"].as_array())
                .cloned()
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let is_curatable = ds_probe
            .and_then(|d| d["is_curatable"].as_bool())
            .unwrap_or(false);
        let active_vid = self.selected_vault_id.clone().unwrap_or_default();
        let ds_q = self.ds_search_input.read(cx).value().trim().to_lowercase();
        let file_q = self.vault_file_search_input.read(cx).value().trim().to_lowercase();

        // 数据仓 6 态筛选
        let db_items: Vec<Value> = db_items_all
            .into_iter()
            .filter(|it| {
                let flag = it["editorial_flag"].as_str().unwrap_or("normal");
                let aired = it["used_in_video"].as_bool().unwrap_or(false)
                    || it["aired"].as_bool().unwrap_or(false);
                let fresh24 = it["is_fresh_24h"].as_bool().unwrap_or(false);
                let pass_f = match self.ds_filter {
                    DatastoreFilter::All => true,
                    DatastoreFilter::Fresh24h => fresh24 && !aired && flag != "ignored",
                    DatastoreFilter::Unbroadcast => !aired && flag != "ignored",
                    DatastoreFilter::Pinned => flag == "pinned",
                    DatastoreFilter::Aired => aired,
                    DatastoreFilter::Ignored => flag == "ignored",
                };
                if !pass_f {
                    return false;
                }
                if ds_q.is_empty() {
                    return true;
                }
                let hay = format!(
                    "{} {} {} {}",
                    it["title"].as_str().unwrap_or(""),
                    it["zh_title"].as_str().unwrap_or(""),
                    it["source"].as_str().unwrap_or(""),
                    it["summary"].as_str().unwrap_or("")
                )
                .to_lowercase();
                hay.contains(&ds_q)
            })
            .collect();

        let filtered_files: Vec<Value> = files
            .into_iter()
            .filter(|f| {
                if file_q.is_empty() {
                    return true;
                }
                let rel = f["rel_path"].as_str().or_else(|| f["path"].as_str()).unwrap_or("");
                let title = f["title"].as_str().unwrap_or("");
                rel.to_lowercase().contains(&file_q) || title.to_lowercase().contains(&file_q)
            })
            .collect();

        let top_bar = div()
            .px(px(18.))
            .py(px(10.))
            .bg(c(p.surface))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .child(
                div().h_flex().flex_wrap().gap(px(6.)).children(
                    vaults.iter().enumerate().map(|(i, v)| {
                        let vid = v["id"].as_str().unwrap_or("").to_owned();
                        let title = v["title"].as_str().unwrap_or(&vid).to_owned();
                        let cnt = v["item_count"].as_u64().unwrap_or(0);
                        let active = vid == active_vid;
                        let vid_c = vid.clone();
                        div()
                            .id(SharedString::from(format!("vtab-{i}")))
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(6.))
                            .bg(c(if active { p.accent_soft } else { p.recess }))
                            .border_1()
                            .border_color(c(if active { p.accent_border } else { p.border }))
                            .text_xs()
                            .font_medium()
                            .text_color(c(if active { p.accent } else { p.ink_secondary }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_vault_id = Some(vid_c.clone());
                                this.vault_read_content = None;
                                this.ds_filter = DatastoreFilter::All;
                                this.load_room_materials(cx);
                            }))
                            .child(if cnt > 0 { format!("{title} ({cnt})") } else { title })
                    }),
                ),
            )
            .child(
                Button::new("mat-refresh")
                    .xsmall()
                    .ghost()
                    .label("刷新库存")
                    .on_click(cx.listener(|this, _, _, cx| this.load_room_materials(cx))),
            );

        let left_items = div()
            .w(px(456.))
            .h_full()
            .p(px(14.))
            .border_r_1()
            .border_color(c(p.border))
            .bg(c(p.rail))
            .v_flex()
            .gap(px(8.))
            .when(ds_probe.is_some(), |d| {
                let total_rows = ds_probe.and_then(|x| x["main_rows"].as_u64()).unwrap_or(db_items.len() as u64);
                let unbroad = ds_probe.and_then(|x| x["unbroadcast_count"].as_u64()).unwrap_or(0);
                let fresh = ds_probe.and_then(|x| x["fresh_24h_unbroadcast"].as_u64()).unwrap_or(0);
                let hdr = if unbroad > 0 {
                    format!("数据库原料 ({total_rows} 条 · 待播 {unbroad} · 24h新料 {fresh})")
                } else {
                    format!("数据库原料条目 ({total_rows} 条)")
                };
                d.child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child(hdr))
                    .child(Input::new(&self.ds_search_input).small())
                    .child(
                        div().flex().flex_wrap().gap(px(4.)).children(
                            [
                                (DatastoreFilter::All, "全部"),
                                (DatastoreFilter::Fresh24h, "24h鲜活"),
                                (DatastoreFilter::Unbroadcast, "待播"),
                                (DatastoreFilter::Pinned, "📌 必讲"),
                                (DatastoreFilter::Aired, "已播"),
                                (DatastoreFilter::Ignored, "已剔除"),
                            ]
                            .into_iter()
                            .map(|(df, lbl)| {
                                let act = self.ds_filter == df;
                                div()
                                    .id(SharedString::from(format!("dsf-{lbl}")))
                                    .cursor_pointer()
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(5.))
                                    .bg(c(if act { p.accent_soft } else { p.surface }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else { p.border }))
                                    .text_xs()
                                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.ds_filter = df;
                                        cx.notify();
                                    }))
                                    .child(lbl)
                            }),
                        ),
                    )
                    .children(db_items.into_iter().take(80).enumerate().map(|(i, it)| {
                        let item_id = it["id"].as_i64().unwrap_or(0);
                        let title = it["title"]
                            .as_str()
                            .or_else(|| it["zh_title"].as_str())
                            .or_else(|| it["headline"].as_str())
                            .unwrap_or("未命名原料")
                            .to_owned();
                        let src = it["source"].as_str().unwrap_or("").to_owned();
                        let summary = it["summary"].as_str().unwrap_or("").to_owned();
                        let url = it["url"].as_str().unwrap_or("").to_owned();
                        let flag = it["editorial_flag"].as_str().unwrap_or("normal").to_owned();
                        let aired = it["used_in_video"].as_bool().unwrap_or(false)
                            || it["aired"].as_bool().unwrap_or(false);
                        let score = it["value_score"].as_f64();
                        let age_h = it["age_hours"].as_f64();
                        let has_shot = it["has_screenshot"].as_bool().unwrap_or(false);
                        let v_p = active_vid.clone();
                        let v_i = active_vid.clone();
                        let v_n = active_vid.clone();
                        let prev_title = title.clone();
                        let prev_body = format!(
                            "### {title}\n\n- **来源**：{src}\n- **状态**：{flag}{}\n- **链接**：{url}\n\n#### 摘要\n\n{summary}",
                            if aired { "（已播）" } else { "" }
                        );
                        div()
                            .id(SharedString::from(format!("dbit-{i}")))
                            .cursor_pointer()
                            .p(px(10.))
                            .rounded(px(8.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border))
                            .v_flex()
                            .gap(px(5.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.vault_read_content = Some((prev_title.clone(), prev_body.clone()));
                                cx.notify();
                            }))
                            .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(title))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(4.))
                                    .when(!src.is_empty(), |x| {
                                        x.child(micro_badge(src, p.ink_muted, p.recess, p.border))
                                    })
                                    .when_some(score, |x, sc| {
                                        x.child(micro_badge(format!("{sc:.1}分"), p.accent, p.accent_soft, p.accent_border))
                                    })
                                    .when_some(age_h, |x, ah| {
                                        x.child(micro_badge(format!("{ah:.0}h前"), p.ink_secondary, p.recess, p.border))
                                    })
                                    .when(has_shot, |x| {
                                        x.child(micro_badge("含实拍图", p.ok, p.ok_soft, p.ok_border))
                                    })
                                    .when(aired, |x| {
                                        x.child(micro_badge("已播", p.ink_muted, p.recess, p.border))
                                    }),
                            )
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(micro_badge(flag, p.ink_secondary, p.recess, p.border))
                                    // 仅未播条目允许策展（与 WebView !aired 规则对齐）
                                    .when(is_curatable && !aired && item_id > 0, |row| {
                                        row.child(
                                            div()
                                                .h_flex()
                                                .gap(px(4.))
                                                .child(
                                                    Button::new(SharedString::from(format!("cur-pin-{i}")))
                                                        .xsmall()
                                                        .ghost()
                                                        .label("置顶")
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.curate_vault_item(v_p.clone(), item_id, "pinned", cx);
                                                        })),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!("cur-ign-{i}")))
                                                        .xsmall()
                                                        .ghost()
                                                        .label("忽略")
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.curate_vault_item(v_i.clone(), item_id, "ignored", cx);
                                                        })),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!("cur-nrm-{i}")))
                                                        .xsmall()
                                                        .ghost()
                                                        .label("正常")
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.curate_vault_item(v_n.clone(), item_id, "normal", cx);
                                                        })),
                                                ),
                                        )
                                    }),
                            )
                    }))
            })
            .when(!media_items.is_empty(), |d| {
                d.child(div().text_xs().font_semibold().text_color(c(p.ink_muted)).child(format!("共享媒体素材 ({})", media_items.len())))
                    .children(media_items.into_iter().take(60).enumerate().map(|(i, m)| {
                        let name = m["name"].as_str().or_else(|| m["id"].as_str()).unwrap_or("素材").to_owned();
                        let cat = m["category"].as_str().unwrap_or("media").to_owned();
                        let pretty = serde_json::to_string_pretty(&m).unwrap_or_default();
                        let name_c = name.clone();
                        div()
                            .id(SharedString::from(format!("mitem-{i}")))
                            .cursor_pointer()
                            .p(px(9.))
                            .rounded(px(7.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .justify_between()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.vault_read_content = Some((name_c.clone(), pretty.clone()));
                                cx.notify();
                            }))
                            .child(div().text_xs().font_medium().child(name))
                            .child(micro_badge(cat, p.ink_secondary, p.recess, p.border))
                    }))
            })
            .when(!filtered_files.is_empty() || !file_q.is_empty(), |d| {
                d.child(div().mt(px(4.)).text_xs().font_semibold().text_color(c(p.ink_muted)).child(format!("文档与配置文件 ({})", filtered_files.len())))
                    .child(Input::new(&self.vault_file_search_input).small())
                    .children(filtered_files.into_iter().enumerate().map(|(i, f)| {
                        let rel = f["rel_path"].as_str().or_else(|| f["path"].as_str()).unwrap_or("").to_owned();
                        let title = f["title"].as_str().filter(|s| !s.is_empty()).unwrap_or(&rel).to_owned();
                        let sz = f["size_bytes"]
                            .as_u64()
                            .or_else(|| f["bytes"].as_u64())
                            .map(format_bytes)
                            .unwrap_or_default();
                        let rel_c = rel.clone();
                        let vid_c = self.selected_vault_id.clone();
                        div()
                            .id(SharedString::from(format!("vfile-{i}")))
                            .cursor_pointer()
                            .p(px(9.))
                            .rounded(px(7.))
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border))
                            .v_flex()
                            .gap(px(2.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.read_vault_file(vid_c.clone(), rel_c.clone(), cx);
                            }))
                            .child(
                                div()
                                    .h_flex()
                                    .justify_between()
                                    .gap(px(6.))
                                    .child(div().text_xs().font_medium().text_color(c(p.ink)).child(title))
                                    .child(div().text_xs().text_color(c(p.ink_muted)).child(sz)),
                            )
                            .child(div().text_xs().text_color(c(p.ink_muted)).child(rel))
                    }))
            })
            .when(vaults.is_empty(), |d| {
                d.child(div().text_xs().text_color(c(p.ink_muted)).child("当前卡带未声明可读素材仓，或正在加载…"))
            })
            .overflow_y_scrollbar();

        let right_preview = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(18.))
            .bg(c(p.page))
            .child(if let Some((ref path, ref body)) = self.vault_read_content {
                let copy_body = body.clone();
                let is_json = path.to_ascii_lowercase().ends_with(".json")
                    || body.trim_start().starts_with('{')
                    || body.trim_start().starts_with('[');
                let rendered = if self.vault_raw_mode {
                    selectable_code_block("mat-raw-view", if is_json { "json" } else { "text" }, body)
                } else if is_json {
                    let pretty = serde_json::from_str::<Value>(body)
                        .ok()
                        .and_then(|v| serde_json::to_string_pretty(&v).ok())
                        .unwrap_or_else(|| body.clone());
                    selectable_code_block("mat-json-view", "json", &pretty)
                } else {
                    selectable_markdown("mat-md-view", body.clone())
                };
                div()
                    .p(px(16.))
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .pb(px(8.))
                            .border_b_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(div().font_semibold().text_sm().child(path.clone()))
                            .child(
                                div()
                                    .h_flex()
                                    .gap(px(6.))
                                    .child(
                                        Button::new("mat-raw-toggle")
                                            .xsmall()
                                            .ghost()
                                            .label(if self.vault_raw_mode { "富文本预览" } else { "原始源码" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.vault_raw_mode = !this.vault_raw_mode;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("mat-copy-btn")
                                            .xsmall()
                                            .ghost()
                                            .label("复制全文")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.copy_to_clipboard(copy_body.clone(), "素材全文", cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(rendered)
            } else {
                div()
                    .text_xs()
                    .text_color(c(p.ink_muted))
                    .child("点击左侧配置文件或素材项即可预览全文内容（支持鼠标划选与一键复制）。")
            })
            .overflow_y_scrollbar();

        div()
            .size_full()
            .v_flex()
            .child(top_bar)
            .child(div().flex_1().min_h_0().h_flex().child(left_items).child(right_preview))
    }

    /// 分页 3：设置（场景预设一键套用 + 按声明顺序渲染参数与中文选项 + 排程与下游联动选择器 + 看门狗 + 删除）
    pub fn render_settings_tab(&self, detail: &Value, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let inst = &detail["instance"];
        let inst_id = inst["id"].as_str().unwrap_or("");
        let card_id = inst["card_id"].as_str().unwrap_or("");
        let card = self
            .catalog_cards
            .iter()
            .find(|c| c["id"].as_str() == Some(card_id));
        let card_title = card
            .and_then(|c| c["title"].as_str())
            .unwrap_or(card_id)
            .to_owned();
        let presets: Vec<Value> = card
            .and_then(|c| c["presets"].as_array())
            .cloned()
            .unwrap_or_default();
        let has_pending = inst["pending_inputs"].is_object();

        let mut sheet = div()
            .max_w(px(880.))
            .mx_auto()
            .p(px(24.))
            .v_flex()
            .gap(px(20.));

        // 0. 场景预设一键套用条
        if !presets.is_empty() {
            sheet = sheet.child(
                div()
                    .p(px(16.))
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(div().font_semibold().text_sm().child("场景预设一键切换"))
                            .child(micro_badge(card_title.clone(), p.ink_secondary, p.recess, p.border)),
                    )
                    .child(div().flex().flex_wrap().gap(px(7.)).children(
                        presets.into_iter().enumerate().map(|(pi, pr)| {
                            let pname = pr["name"]
                                .as_str()
                                .or_else(|| pr["id"].as_str())
                                .unwrap_or("预设")
                                .to_owned();
                            div()
                                .id(SharedString::from(format!("set-pre-{pi}")))
                                .cursor_pointer()
                                .px(px(10.))
                                .py(px(5.))
                                .rounded(px(7.))
                                .bg(c(p.accent_soft))
                                .border_1()
                                .border_color(c(p.accent_border))
                                .text_xs()
                                .font_semibold()
                                .text_color(c(p.accent))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.apply_preset_to_room(&pr, false, window, cx);
                                }))
                                .child(pname)
                        }),
                    )),
            );
        }

        // 1. 下轮热更新参数（严格按 card.inputs 顺序渲染 + 显示中文 choice_labels 与描述）
        let mut hot_group = div()
            .p(px(18.))
            .rounded(px(10.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border))
            .v_flex()
            .gap(px(12.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_semibold().text_sm().child("下轮参数热更新"))
                    .child(micro_badge(
                        if has_pending { "已有待生效热更新" } else { "下一轮自动生效" },
                        if has_pending { p.accent } else { p.ink_muted },
                        if has_pending { p.accent_soft } else { p.recess },
                        if has_pending { p.accent_border } else { p.border },
                    )),
            );

        for key in &self.hot_input_order {
            let Some(ent) = self.hot_inputs.get(key) else {
                continue;
            };
            let meta = card
                .and_then(|c| c["inputs"].as_array())
                .and_then(|arr| arr.iter().find(|i| i["key"].as_str() == Some(key.as_str())));
            let label = meta
                .and_then(|m| m["label"].as_str())
                .unwrap_or(key.as_str())
                .to_owned();
            let desc = meta
                .and_then(|m| m["description"].as_str())
                .unwrap_or("")
                .to_owned();
            let inp_type = meta.and_then(|m| m["type"].as_str()).unwrap_or("string");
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
            let show_preview = inp_type == "string"
                && (key.contains("file")
                    || key.contains("path")
                    || key.contains("script")
                    || key.contains("source")
                    || key.contains("track")
                    || key.contains("url")
                    || key.contains("keyword")
                    || cur_val.contains('.'));
            let key_prev = key.clone();
            let val_prev = cur_val.clone();

            let mut row = div()
                .v_flex()
                .gap(px(4.))
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().font_medium().text_color(c(p.ink_secondary)).child(format!("{label} ({key})")))
                        .when(show_preview, |x| {
                            x.child(
                                Button::new(SharedString::from(format!("prev-in-{key}")))
                                    .xsmall()
                                    .ghost()
                                    .label("原料快览 / 选文件")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.preview_input_material(key_prev.clone(), val_prev.clone(), cx);
                                    })),
                            )
                        }),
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
                            .id(SharedString::from(format!("ch-{key}-{ci}")))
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
            hot_group = hot_group.child(row);
        }

        hot_group = hot_group.child(
            div()
                .pt(px(8.))
                .h_flex()
                .justify_end()
                .child(
                    Button::new("save-hot-inputs")
                        .small()
                        .primary()
                        .label("保存下轮参数")
                        .on_click(cx.listener(|this, _, _, cx| this.save_hot_inputs(cx))),
                ),
        );

        // 2. 运行排程、限时定量与跨房联动（含下游房间选择器 edit_wake_target！）
        let other_rooms: Vec<(String, String)> = self
            .instances
            .iter()
            .filter_map(|i| {
                let id = i["id"].as_str()?;
                if id == inst_id {
                    return None;
                }
                let name = i["name"].as_str().unwrap_or(id);
                Some((id.to_owned(), name.to_owned()))
            })
            .collect();

        let trigger_group = div()
            .p(px(18.))
            .rounded(px(10.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border))
            .v_flex()
            .gap(px(12.))
            .child(div().font_semibold().text_sm().child("运行排程、限时定量与跨房联动"))
            .child(
                div().h_flex().gap(px(6.)).children(
                    [("manual", "手动触发"), ("interval", "每隔固定秒"), ("daily_at", "每日固定时刻")]
                        .into_iter()
                        .map(|(k, lbl)| {
                            let act = self.edit_trigger_kind == k;
                            div()
                                .id(SharedString::from(format!("et-{k}")))
                                .cursor_pointer()
                                .px(px(10.))
                                .py(px(5.))
                                .rounded(px(6.))
                                .bg(c(if act { p.accent_soft } else { p.recess }))
                                .border_1()
                                .border_color(c(if act { p.accent_border } else { p.border }))
                                .text_xs()
                                .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.edit_trigger_kind = k.into();
                                    cx.notify();
                                }))
                                .child(lbl)
                        }),
                ),
            )
            .child(
                div()
                    .h_flex()
                    .gap(px(10.))
                    .when(self.edit_trigger_kind == "interval", |d| {
                        d.child(
                            div()
                                .flex_1()
                                .v_flex()
                                .gap(px(4.))
                                .child(div().text_xs().text_color(c(p.ink_muted)).child("间隔（秒）"))
                                .child(Input::new(&self.edit_interval_input).small()),
                        )
                    })
                    .when(self.edit_trigger_kind == "daily_at", |d| {
                        d.child(
                            div()
                                .flex_1()
                                .v_flex()
                                .gap(px(4.))
                                .child(div().text_xs().text_color(c(p.ink_muted)).child("每日时刻 (HH:MM)"))
                                .child(Input::new(&self.edit_daily_input).small()),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .v_flex()
                            .gap(px(4.))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("限时自动停机（小时，0=常驻）"))
                            .child(Input::new(&self.edit_run_hours_input).small()),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .v_flex()
                            .gap(px(4.))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("定量停机（轮数，0=不限）"))
                            .child(Input::new(&self.edit_max_rounds_input).small()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .v_flex()
                            .gap(px(4.))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("鲜活新料满 N 条即唤醒下游"))
                            .child(Input::new(&self.edit_wake_fresh_input).small()),
                    ),
            )
            .child(
                div()
                    .v_flex()
                    .gap(px(5.))
                    .child(div().text_xs().text_color(c(p.ink_muted)).child("本房完成后自动唤醒的下游房间（on_complete_wake_instance_id）"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(5.))
                            .child(
                                div()
                                    .id("ewake-none")
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(4.))
                                    .rounded(px(6.))
                                    .bg(c(if self.edit_wake_target.is_empty() { p.accent_soft } else { p.recess }))
                                    .border_1()
                                    .border_color(c(if self.edit_wake_target.is_empty() { p.accent_border } else { p.border }))
                                    .text_xs()
                                    .text_color(c(if self.edit_wake_target.is_empty() { p.accent } else { p.ink_secondary }))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.edit_wake_target.clear();
                                        cx.notify();
                                    }))
                                    .child("不联动下游"),
                            )
                            .children(other_rooms.into_iter().enumerate().map(|(oi, (oid, oname))| {
                                let act = self.edit_wake_target == oid;
                                let oid_c = oid.clone();
                                div()
                                    .id(SharedString::from(format!("ewake-{oi}")))
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(4.))
                                    .rounded(px(6.))
                                    .bg(c(if act { p.accent_soft } else { p.recess }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else { p.border }))
                                    .text_xs()
                                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.edit_wake_target = oid_c.clone();
                                        cx.notify();
                                    }))
                                    .child(oname)
                            })),
                    ),
            )
            .child(
                div()
                    .pt(px(6.))
                    .h_flex()
                    .justify_end()
                    .child(
                        Button::new("save-trigger-btn")
                            .small()
                            .primary()
                            .label("更新排程与联动")
                            .on_click(cx.listener(|this, _, _, cx| this.save_trigger_settings(cx))),
                    ),
            );

        // 3. 看门狗哨兵与周期复盘
        let watchdog_group = div()
            .p(px(18.))
            .rounded(px(10.))
            .bg(c(p.surface))
            .border_1()
            .border_color(c(p.border))
            .v_flex()
            .gap(px(12.))
            .child(
                div()
                    .h_flex()
                    .justify_between()
                    .child(div().font_semibold().text_sm().child("看门狗哨兵与周期复盘"))
                    .child(
                        Button::new("wd-toggle-on")
                            .xsmall()
                            .ghost()
                            .label(if self.wd_enabled { "状态：已开启（点此关闭）" } else { "状态：已关闭（点此开启）" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.wd_enabled = !this.wd_enabled;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .v_flex()
                            .gap(px(4.))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("连续空产出预警（轮）"))
                            .child(Input::new(&self.wd_empty_streak_input).small()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .v_flex()
                            .gap(px(4.))
                            .child(div().text_xs().text_color(c(p.ink_muted)).child("每 N 轮自动触发复盘"))
                            .child(Input::new(&self.wd_reflect_every_input).small()),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("wd-refl-now")
                            .small()
                            .ghost()
                            .label("立即复盘")
                            .on_click(cx.listener(|this, _, _, cx| this.trigger_reflection(cx))),
                    )
                    .child(
                        Button::new("wd-save-btn")
                            .small()
                            .primary()
                            .label("保存看门狗配置")
                            .on_click(cx.listener(|this, _, _, cx| this.save_watchdog_settings(cx))),
                    ),
            );

        // 4. 危险区：二次确认删除实例房间
        let danger_group = div()
            .p(px(16.))
            .rounded(px(10.))
            .bg(c(p.err_soft))
            .border_1()
            .border_color(c(p.err_border))
            .h_flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .v_flex()
                    .gap(px(3.))
                    .child(div().text_sm().font_semibold().text_color(c(p.err)).child("删除此实例房间"))
                    .child(div().text_xs().text_color(c(p.ink_secondary)).child("清除独立记忆与排程，不影响原卡带与 arsenal.db 原料库")),
            )
            .child(if self.delete_confirm_armed {
                div()
                    .h_flex()
                    .gap(px(6.))
                    .child(
                        Button::new("del-cancel")
                            .small()
                            .ghost()
                            .label("取消")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.delete_confirm_armed = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("del-confirm")
                            .small()
                            .danger()
                            .label("确认永久删除")
                            .on_click(cx.listener(|this, _, _, cx| this.delete_current_instance(cx))),
                    )
            } else {
                div().child(
                    Button::new("del-arm")
                        .small()
                        .danger()
                        .label("删除房间")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.delete_confirm_armed = true;
                            cx.notify();
                        })),
                )
            });

        let budget_release_group = self.render_room_budget_and_release_card(detail, cx);

        sheet = sheet
            .child(hot_group)
            .child(trigger_group)
            .child(watchdog_group)
            .child(budget_release_group)
            .child(danger_group);

        div().size_full().child(div().size_full().child(sheet).overflow_y_scrollbar())
    }

    /// 分页 4：日志与三层策略分工边界
    pub fn render_logs_tab(&self, detail: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let logs = detail["logs"].as_array().cloned().unwrap_or_default();
        let all_filtered: Vec<Value> = logs
            .into_iter()
            .rev()
            .filter(|l| {
                let kind = l["kind"].as_str().unwrap_or("").to_lowercase();
                let msg = l["message"].as_str().unwrap_or("").to_lowercase();
                match self.log_filter {
                    LogFilter::All => true,
                    LogFilter::Error => {
                        ["error", "fail", "hold", "diag", "warn", "denied", "miss", "unknown", "watchdog"]
                            .iter()
                            .any(|kw| kind.contains(kw) || msg.contains(kw))
                    }
                    LogFilter::Round => {
                        kind.starts_with("round_")
                            || kind.contains("wake")
                            || kind.contains("trigger")
                            || kind.contains("recovery")
                            || kind.contains("quota")
                    }
                }
            })
            .collect();
        let total_matched = all_filtered.len();
        let limit = if self.log_show_all { total_matched } else { 120 };
        let shown: Vec<Value> = all_filtered.into_iter().take(limit).collect();

        let policy_val = detail
            .get("policy")
            .filter(|v| !v.is_null())
            .unwrap_or(&detail["effective_policy"]);
        let policy_pretty = serde_json::to_string_pretty(policy_val).unwrap_or_default();
        let pol_copy = policy_pretty.clone();

        let body = div()
            .max_w(px(980.))
            .mx_auto()
            .p(px(20.))
            .v_flex()
            .gap(px(14.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div().h_flex().gap(px(4.)).p(px(3.)).rounded(px(8.)).bg(c(p.recess)).children(
                            [(LogFilter::All, "全部日志"), (LogFilter::Error, "仅看异常/告警"), (LogFilter::Round, "仅看轮次/触发")]
                                .into_iter()
                                .map(|(lf, lbl)| {
                                    let act = self.log_filter == lf;
                                    div()
                                        .id(SharedString::from(format!("lf-{lbl}")))
                                        .cursor_pointer()
                                        .px(px(10.))
                                        .py(px(4.))
                                        .rounded(px(6.))
                                        .bg(c(if act { p.surface } else { p.recess }))
                                        .text_xs()
                                        .text_color(c(if act { p.ink } else { p.ink_muted }))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.log_filter = lf;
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
                            .child(div().text_xs().text_color(c(p.ink_muted)).child(format!("展示 {} / 共 {total_matched} 条", shown.len())))
                            .when(total_matched > 120, |d| {
                                d.child(
                                    Button::new("logs-show-all")
                                        .xsmall()
                                        .ghost()
                                        .label(if self.log_show_all { "收起为 120 条" } else { "显示全部" })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.log_show_all = !this.log_show_all;
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(4.))
                    .children(shown.into_iter().map(|l| {
                        let ts = l["timestamp_epoch"].as_u64().map(format_epoch_short).unwrap_or_default();
                        let kind = l["kind"].as_str().unwrap_or("info").to_owned();
                        let msg = l["message"].as_str().unwrap_or("").to_owned();
                        let kl = kind.to_lowercase();
                        let is_err = ["error", "fail", "denied", "unknown", "hold"]
                            .iter()
                            .any(|kw| kl.contains(kw));
                        let is_warn = kl.contains("warn") || kl.contains("miss") || kl.contains("watchdog");
                        div()
                            .px(px(6.))
                            .py(px(5.))
                            .rounded(px(5.))
                            .bg(c(if is_err { p.err_soft } else if is_warn { p.warn_soft } else { p.surface }))
                            .border_b_1()
                            .border_color(c(p.recess))
                            .h_flex()
                            .gap(px(10.))
                            .text_xs()
                            .child(div().w(px(95.)).flex_shrink_0().text_color(c(p.ink_muted)).child(ts))
                            .child(
                                div()
                                    .w(px(148.))
                                    .flex_shrink_0()
                                    .font_medium()
                                    .text_color(c(if is_err { p.err } else if is_warn { p.warn } else { p.accent }))
                                    .child(kind),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(c(if is_err { p.err } else { p.ink_secondary }))
                                    .child(msg),
                            )
                    })),
            )
            .child({
                let mut pol_card = div()
                    .p(px(14.))
                    .rounded(px(10.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .id("toggle-policy-card")
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_semibold()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.policy_expanded = !this.policy_expanded;
                                        cx.notify();
                                    }))
                                    .child(format!(
                                        "{} 策略分工与三层权限边界（effective_policy）",
                                        if self.policy_expanded { "▾" } else { "▸" }
                                    )),
                            )
                            .child(
                                Button::new("copy-policy-json")
                                    .xsmall()
                                    .ghost()
                                    .label("复制策略 JSON")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_to_clipboard(pol_copy.clone(), "权限策略 JSON", cx);
                                    })),
                            ),
                    );
                if self.policy_expanded {
                    let render_col = |title: &'static str, keys: Vec<String>| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .p(px(10.))
                            .rounded(px(8.))
                            .bg(c(p.rail))
                            .v_flex()
                            .gap(px(5.))
                            .child(div().text_xs().font_semibold().text_color(c(p.ink)).child(title))
                            .child(div().text_xs().text_color(c(p.ink_secondary)).child(if keys.is_empty() {
                                "（无）".into()
                            } else {
                                keys.join(" · ")
                            }))
                    };
                    let extract_arr = |k: &str| -> Vec<String> {
                        policy_val[k]
                            .as_array()
                            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                            .unwrap_or_default()
                    };
                    let editable = extract_arr("editable_inputs");
                    let locked = extract_arr("locked_inputs");
                    let allowed_ops = extract_arr("allowed_steward_actions");
                    pol_card = pol_card
                        .child(
                            div()
                                .h_flex()
                                .gap(px(10.))
                                .child(render_col("开放可调参数层", editable))
                                .child(render_col("锁定受保护字段", locked))
                                .child(render_col("本机授权管家动作", allowed_ops)),
                        )
                        .child(selectable_code_block("policy-json-code", "json", &policy_pretty));
                }
                pol_card
            });

        div().size_full().child(div().size_full().child(body).overflow_y_scrollbar())
    }
}
