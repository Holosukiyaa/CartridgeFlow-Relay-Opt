//! 1:1 严格对齐 `运行台.zip/src/views/RoomTabs.tsx (MaterialsTab)` + `ConfigTab.tsx` + `LogsTab.tsx`。
//! 全部数据严格绑定真实后端字段：
//! - 素材仓：`vault_detail["datastore"]["recent_items"]`（6 态筛选 + pinned/normal/ignored 策展）、`vault_detail["items"]`（媒体仓）、`vault_detail["files"]`（文档与 JSON 仓）
//! - 配置页：`self.catalog_cards` 中的真实 `presets` / `inputs`（中文标签、枚举芯片、原料快览）+ 排程与 24h 时间轴 + 折叠高级
//! - 日志页：`detail["logs"]`（真实日志流）、`detail["memory"]["rounds"]`（按轮次总览）、`detail["effective_policy"]`（真实权限边界）

use crate::runtime_app::RuntimeDeskApp;
use crate::runtime_app::state::*;
use crate::theme::c;
use crate::ui_kit::{btn_outline, dot, field_label, lav_pill, toggle_pill};
use crate::widgets::{lucide_icon, selectable_markdown};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::StyledExt;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px, relative,
};
use serde_json::Value;

impl RuntimeDeskApp {
    /// 1:1 渲染 `RoomTabs.tsx` `MaterialsTab`（左侧 ListPane：全部仓切换 + 搜索 + 6 态筛选 + 真实条目/文件；右侧带框阅读与策展舞台）。
    pub fn render_materials_tab(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let vaults = &self.vault_summaries;
        if vaults.is_empty() {
            return div()
                .flex_1()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(div().text_size(px(14.)).font_semibold().text_color(c(p.ink)).child("本房间暂未声明素材仓"))
                .child(div().text_size(px(12.)).text_color(c(p.ink_muted)).child("当卡带声明外部数据仓、媒体仓或文档仓后，会在此自动挂载。"))
                .child(
                    div()
                        .id("mat-empty-refresh")
                        .mt(px(4.))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.load_room_materials(cx)))
                        .child(btn_outline(Some("refresh-cw"), "重新扫描", p).h(px(28.))),
                );
        }

        let active_vid = self
            .selected_vault_id
            .clone()
            .or_else(|| vaults.first().and_then(|v| v["id"].as_str()).map(str::to_owned))
            .unwrap_or_default();
        let cur_summary = vaults
            .iter()
            .find(|v| v["id"].as_str() == Some(active_vid.as_str()))
            .cloned()
            .unwrap_or(Value::Null);
        let v_title = cur_summary["title"]
            .as_str()
            .unwrap_or(&active_vid)
            .to_owned();

        // 真实后端数据结构解析
        let vdetail = self.vault_detail.as_ref();
        let vkind = vdetail
            .and_then(|v| v["kind"].as_str())
            .or_else(|| cur_summary["kind"].as_str())
            .unwrap_or("docs");
        let ds_probe = vdetail
            .and_then(|v| v.get("datastore"))
            .filter(|x| x.is_object());
        let is_curatable = ds_probe
            .and_then(|d| d["is_curatable"].as_bool())
            .unwrap_or(false);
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
        let files_all = vdetail
            .and_then(|v| v["files"].as_array())
            .cloned()
            .unwrap_or_default();

        let ds_q = self.ds_search_input.read(cx).value().trim().to_lowercase();
        let file_q = self.vault_file_search_input.read(cx).value().trim().to_lowercase();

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

        let filtered_files: Vec<Value> = files_all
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

        let total_shown = db_items.len() + media_items.len() + filtered_files.len();
        let active_key = self
            .vault_read_content
            .as_ref()
            .map(|(k, _)| k.as_str())
            .unwrap_or("");

        // ===== 左侧 316px ListPane（完整承接多仓切换、搜索、6 态筛选与真实条目） =====
        let left_pane = div()
            .w(px(316.))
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
                    .px(px(14.))
                    .pt(px(14.))
                    .pb(px(12.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(10.))
                    // 多仓分段/胶囊切换条（展示全部挂载仓，绝不截断隐藏）
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(4.))
                            .children(vaults.iter().enumerate().map(|(vi, vs)| {
                                let vid = vs["id"].as_str().unwrap_or("").to_owned();
                                let ttl = vs["title"].as_str().unwrap_or(&vid);
                                let cnt = vs["item_count"].as_u64().unwrap_or(0);
                                let short: String = if ttl.chars().count() > 9 {
                                    format!("{}…", ttl.chars().take(8).collect::<String>())
                                } else {
                                    ttl.to_owned()
                                };
                                let act = vid == active_vid;
                                let vid_c = vid.clone();
                                div()
                                    .id(SharedString::from(format!("mat-v-{vi}")))
                                    .cursor_pointer()
                                    .h(px(28.))
                                    .px(px(9.))
                                    .rounded(px(6.))
                                    .bg(c(if act { p.surface } else { p.page }))
                                    .border_1()
                                    .border_color(c(if act { p.border_strong } else { p.border }))
                                    .h_flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .text_size(px(11.5))
                                    .font_medium()
                                    .text_color(c(if act { p.ink } else { p.ink_muted }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.selected_vault_id = Some(vid_c.clone());
                                        this.vault_read_content = None;
                                        this.ds_filter = DatastoreFilter::All;
                                        this.load_room_materials(cx);
                                    }))
                                    .child(short)
                                    .when(cnt > 0, |d| {
                                        d.child(div().text_size(px(10.5)).text_color(c(p.ink_muted)).child(cnt.to_string()))
                                    })
                            })),
                    )
                    // 搜索框
                    .child(if ds_probe.is_some() {
                        Input::new(&self.ds_search_input)
                    } else {
                        Input::new(&self.vault_file_search_input)
                    })
                    // 若是数据仓，提供克制文本式 6 态筛选
                    .when(ds_probe.is_some(), |d| {
                        d.child(
                            div().flex().flex_wrap().gap(px(10.)).children(
                                [
                                    (DatastoreFilter::All, "全部"),
                                    (DatastoreFilter::Fresh24h, "24h鲜活"),
                                    (DatastoreFilter::Unbroadcast, "待播"),
                                    (DatastoreFilter::Pinned, "必讲"),
                                    (DatastoreFilter::Aired, "已播"),
                                    (DatastoreFilter::Ignored, "已剔除"),
                                ]
                                .into_iter()
                                .map(|(df, lbl)| {
                                    let act = self.ds_filter == df;
                                    div()
                                        .id(SharedString::from(format!("dsf-{lbl}")))
                                        .cursor_pointer()
                                        .text_size(px(11.5))
                                        .font_medium()
                                        .text_color(c(if act { p.ink } else { p.ink_muted }))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.ds_filter = df;
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                }),
                            ),
                        )
                    })
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(11.))
                            .text_color(c(p.ink_muted))
                            .child(div().truncate().child(v_title.clone()))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(format!("{total_shown} 项"))
                                    .child(
                                        div()
                                            .id("mat-refresh-btn")
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.load_room_materials(cx);
                                            }))
                                            .child(lucide_icon("refresh-cw", 11.5, p.ink_muted)),
                                    ),
                            ),
                    ),
            )
            // 列表滚动区（零嵌套溢出，严格 overflow_hidden + size_full + overflow_y_scrollbar）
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
                            .gap(px(4.))
                            // 1. 数据仓原料列表
                            .children(db_items.into_iter().take(80).enumerate().map(|(i, it)| {
                                let item_id = it["id"].as_i64().unwrap_or(0);
                                let title = it["title"]
                                    .as_str()
                                    .filter(|s| !s.trim().is_empty())
                                    .or_else(|| it["zh_title"].as_str().filter(|s| !s.trim().is_empty()))
                                    .or_else(|| it["seed_title"].as_str().filter(|s| !s.trim().is_empty()))
                                    .or_else(|| it["raw_title"].as_str().filter(|s| !s.trim().is_empty()))
                                    .or_else(|| it["headline"].as_str().filter(|s| !s.trim().is_empty()))
                                    .unwrap_or("未命名原料")
                                    .to_owned();
                                let src = it["source"]
                                    .as_str()
                                    .filter(|s| !s.trim().is_empty())
                                    .or_else(|| it["track_name"].as_str())
                                    .or_else(|| it["source_name"].as_str())
                                    .unwrap_or("")
                                    .to_owned();
                                let summary = it["summary"]
                                    .as_str()
                                    .filter(|s| !s.trim().is_empty())
                                    .or_else(|| it["opening_hook"].as_str())
                                    .or_else(|| it["hook_formula"].as_str())
                                    .unwrap_or("")
                                    .to_owned();
                                let url = it["url"].as_str().unwrap_or("").to_owned();
                                let flag = it["editorial_flag"].as_str().unwrap_or("normal").to_owned();
                                let aired = it["used_in_video"].as_bool().unwrap_or(false)
                                    || it["aired"].as_bool().unwrap_or(false);
                                let score_s = it["value_score"]
                                    .as_f64()
                                    .map(|sc| format!(" · {sc:.1}分"))
                                    .unwrap_or_default();
                                let act = active_key == title;
                                let prev_title = title.clone();
                                let prev_body = format!(
                                    "### {title}\n\n- **来源**：{src}\n- **策展状态**：{flag}{}\n- **链接**：{url}\n\n#### 摘要\n\n{summary}",
                                    if aired { "（已播）" } else { "" }
                                );
                                let v_p = active_vid.clone();
                                let v_i = active_vid.clone();
                                let v_n = active_vid.clone();
                                div()
                                    .id(SharedString::from(format!("mat-db-{i}")))
                                    .relative()
                                    .cursor_pointer()
                                    .rounded(px(6.))
                                    .px(px(12.))
                                    .py(px(9.))
                                    .bg(c(if act { p.surface } else { p.rail }))
                                    .when(act, |d| d.border_1().border_color(c(p.border)))
                                    .v_flex()
                                    .gap(px(4.))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.vault_read_content =
                                            Some((prev_title.clone(), prev_body.clone()));
                                        cx.notify();
                                    }))
                                    .when(act, |d| {
                                        d.child(div().absolute().left(px(0.)).top(px(11.)).child(lav_pill(16.0, p.lav)))
                                    })
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .font_medium()
                                            .text_color(c(if act { p.ink } else { p.ink_secondary }))
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(11.))
                                                    .text_color(c(if flag == "pinned" {
                                                        p.accent
                                                    } else if flag == "ignored" {
                                                        p.ink_muted
                                                    } else {
                                                        p.ink_muted
                                                    }))
                                                    .child(format!(
                                                        "{src}{score_s}{}",
                                                        if flag == "pinned" {
                                                            " · 必讲"
                                                        } else if aired {
                                                            " · 已播"
                                                        } else if flag == "ignored" {
                                                            " · 已忽略"
                                                        } else {
                                                            ""
                                                        }
                                                    )),
                                            )
                                            .when(is_curatable && !aired && item_id > 0, |row| {
                                                row.child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .h_flex()
                                                        .gap(px(6.))
                                                        .text_size(px(11.))
                                                        .child(
                                                            div()
                                                                .id(SharedString::from(format!("cur-pin-{i}")))
                                                                .cursor_pointer()
                                                                .text_color(c(if flag == "pinned" { p.accent } else { p.ink_muted }))
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.curate_vault_item(v_p.clone(), item_id, "pinned", cx);
                                                                }))
                                                                .child("置顶"),
                                                        )
                                                        .child(
                                                            div()
                                                                .id(SharedString::from(format!("cur-ign-{i}")))
                                                                .cursor_pointer()
                                                                .text_color(c(p.ink_muted))
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.curate_vault_item(v_i.clone(), item_id, "ignored", cx);
                                                                }))
                                                                .child("忽略"),
                                                        )
                                                        .when(flag != "normal", |x| {
                                                            x.child(
                                                                div()
                                                                    .id(SharedString::from(format!("cur-nrm-{i}")))
                                                                    .cursor_pointer()
                                                                    .text_color(c(p.ink_muted))
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        cx.stop_propagation();
                                                                        this.curate_vault_item(v_n.clone(), item_id, "normal", cx);
                                                                    }))
                                                                    .child("恢复"),
                                                            )
                                                        }),
                                                )
                                            }),
                                    )
                            }))
                            // 2. 媒体仓条目列表
                            .children(media_items.into_iter().take(60).enumerate().map(|(i, m)| {
                                let name = m["name"]
                                    .as_str()
                                    .or_else(|| m["id"].as_str())
                                    .unwrap_or("素材")
                                    .to_owned();
                                let cat = m["category"].as_str().unwrap_or("media").to_owned();
                                let mpath = m["path"]
                                    .as_str()
                                    .or_else(|| m["file_path"].as_str())
                                    .unwrap_or("—")
                                    .to_owned();
                                let mnote = m["description"]
                                    .as_str()
                                    .or_else(|| m["note"].as_str())
                                    .unwrap_or("已入库共享媒体资产，可直接被卡带引用或让本房管家替换。")
                                    .to_owned();
                                let human_md = format!(
                                    "# {name}\n\n- **素材分类**：{cat}\n- **存储位置**：`{mpath}`\n- **说明**：{mnote}\n"
                                );
                                let act = active_key == name;
                                let name_c = name.clone();
                                div()
                                    .id(SharedString::from(format!("mat-med-{i}")))
                                    .relative()
                                    .cursor_pointer()
                                    .rounded(px(6.))
                                    .px(px(12.))
                                    .py(px(9.))
                                    .bg(c(if act { p.surface } else { p.rail }))
                                    .when(act, |d| d.border_1().border_color(c(p.border)))
                                    .v_flex()
                                    .gap(px(3.))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.vault_read_content = Some((name_c.clone(), human_md.clone()));
                                        cx.notify();
                                    }))
                                    .when(act, |d| {
                                        d.child(div().absolute().left(px(0.)).top(px(11.)).child(lav_pill(16.0, p.lav)))
                                    })
                                    .child(div().truncate().text_size(px(12.5)).font_medium().text_color(c(if act { p.ink } else { p.ink_secondary })).child(name))
                                    .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child(cat))
                            }))
                            // 3. 文档与配置文件列表
                            .children(filtered_files.into_iter().enumerate().map(|(i, f)| {
                                let rel = f["rel_path"]
                                    .as_str()
                                    .or_else(|| f["path"].as_str())
                                    .unwrap_or("")
                                    .to_owned();
                                let title = f["title"]
                                    .as_str()
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or(&rel)
                                    .to_owned();
                                let sz = f["size_bytes"]
                                    .as_u64()
                                    .or_else(|| f["bytes"].as_u64())
                                    .map(format_bytes)
                                    .unwrap_or_default();
                                let act = active_key == rel;
                                let rel_c = rel.clone();
                                let vid_c = self.selected_vault_id.clone();
                                div()
                                    .id(SharedString::from(format!("mat-file-{i}")))
                                    .relative()
                                    .cursor_pointer()
                                    .rounded(px(6.))
                                    .px(px(12.))
                                    .py(px(9.))
                                    .bg(c(if act { p.surface } else { p.rail }))
                                    .when(act, |d| d.border_1().border_color(c(p.border)))
                                    .v_flex()
                                    .gap(px(3.))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.read_vault_file(vid_c.clone(), rel_c.clone(), cx);
                                    }))
                                    .when(act, |d| {
                                        d.child(div().absolute().left(px(0.)).top(px(11.)).child(lav_pill(16.0, p.lav)))
                                    })
                                    .child(div().truncate().text_size(px(12.5)).font_medium().text_color(c(if act { p.ink } else { p.ink_secondary })).child(title))
                                    .child(div().truncate().text_size(px(11.)).text_color(c(p.ink_muted)).child(if sz.is_empty() { rel } else { format!("{rel} · {sz}") }))
                            }))
                            .when(total_shown == 0, |d| {
                                d.child(
                                    div()
                                        .py(px(28.))
                                        .text_center()
                                        .text_size(px(12.))
                                        .text_color(c(p.ink_muted))
                                        .child(if vdetail.is_none() {
                                            "正在加载素材仓内容…"
                                        } else {
                                            "当前筛选条件下暂无条目"
                                        }),
                                )
                            })
                            .overflow_y_scrollbar(),
                    ),
            );

        // ===== 右侧 max-w-[760px] 纯人类可读阅读舞台（彻底清零原始 JSON） =====
        let right_inner = if let Some((ref path, ref content)) = self.vault_read_content {
            let cp = content.clone();
            let path_for_ai = path.clone();
            let v_title_ai = v_title.clone();
            let is_json = path.to_ascii_lowercase().ends_with(".json")
                || content.trim_start().starts_with('{')
                || content.trim_start().starts_with('[');
            let rendered = if is_json {
                if let Ok(parsed) = serde_json::from_str::<Value>(content) {
                    crate::human_view::render_human_json_cards(
                        "rt-mat-human",
                        &parsed,
                        p,
                        Some("当前规则文档暂无条目，可点击右上角『让管家修改』直接补充。"),
                    )
                    .into_any_element()
                } else {
                    selectable_markdown("mat-md-fallback", content.clone())
                }
            } else {
                selectable_markdown("mat-md-view", content.clone())
            };

            div()
                .w_full()
                .max_w(px(760.))
                .mx_auto()
                .px(px(36.))
                .py(px(28.))
                .child(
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
                                .child(lucide_icon(if is_json { "database" } else { "book-open" }, 14.0, p.ink_muted))
                                .child(div().flex_1().min_w_0().truncate().text_size(px(12.)).text_color(c(p.ink_secondary)).child(format!("{v_title} / {path}")))
                                .child(
                                    div()
                                        .id("mat-ask-ai")
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_steward_with_prompt(
                                                format!("帮我修改素材仓「{v_title_ai}」中的 `{path_for_ai}`："),
                                                window,
                                                cx,
                                            );
                                        }))
                                        .child(
                                            btn_outline(Some("sparkles"), "让管家修改", p)
                                                .h(px(26.))
                                                .text_size(px(11.5)),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("mat-cp-doc")
                                        .cursor_pointer()
                                        .h_flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .text_size(px(12.))
                                        .text_color(c(p.ink_secondary))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.copy_to_clipboard(cp.clone(), "素材内容", cx);
                                        }))
                                        .child(lucide_icon("copy", 12.5, p.ink_muted))
                                        .child("复制"),
                                ),
                        )
                        .child(div().px(px(26.)).py(px(22.)).child(rendered)),
                )
        } else {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .child(lucide_icon("folder-open", 20.0, p.ink_muted))
                .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink_secondary)).child("选择左侧条目或文档以预览"))
                .child(div().text_size(px(12.)).text_color(c(p.ink_muted)).child("支持 Markdown / JSON 格式化阅读、鼠标划选与一键复制"))
        };

        let right_stage = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(div().size_full().child(right_inner).overflow_y_scrollbar());

        div()
            .size_full()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .flex()
            .flex_row()
            .items_stretch()
            .child(left_pane)
            .child(right_stage)
    }

    /// 1:1 渲染 `ConfigTab.tsx`（绑定真实 `self.catalog_cards` 中的 presets / inputs + 排程时间轴 + 折叠高级）。
    pub fn render_settings_tab(
        &self,
        detail: &Value,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p();
        let inst = &detail["instance"];
        let card_id = inst["card_id"].as_str().unwrap_or("").to_owned();
        let status = inst["status"].as_str().unwrap_or("paused");
        let cadence = format_trigger_short(&inst["trigger"]);
        let next_txt = inst["trigger"]["next_due_epoch"]
            .as_u64()
            .map(format_epoch_short)
            .unwrap_or_else(|| if status == "paused" { "已暂停".into() } else { "待触发".into() });
        let today_cost = detail["usage_summary"]["today_cost_usd"].as_f64().unwrap_or(0.0);
        let budget_usd = self.room_budget_cost_input.read(cx).value().parse::<f64>().unwrap_or(0.50);
        let used_pct = if budget_usd > 0.0 {
            ((today_cost / budget_usd) as f32).clamp(0.0, 1.0)
        } else {
            0.05
        };
        let rev = detail["release"]["current_rev"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("r01");

        // 真实后端路径：从 self.catalog_cards 获取当前卡带的 presets 与 inputs 元数据
        let card_val = self
            .catalog_cards
            .iter()
            .find(|c| c["id"].as_str() == Some(card_id.as_str()))
            .cloned()
            .unwrap_or(Value::Null);
        let presets = card_val["presets"].as_array().cloned().unwrap_or_default();
        let card_inputs = card_val["inputs"].as_array().cloned().unwrap_or_default();

        // ===== 1. 顶部 4 格精简状态条 =====
        let estimate_strip = div()
            .rounded(px(12.))
            .border_1()
            .border_color(c(p.border))
            .bg(c(p.surface))
            .overflow_hidden()
            .h_flex()
            .child(
                div()
                    .flex_1()
                    .px(px(18.))
                    .py(px(14.))
                    .v_flex()
                    .gap(px(4.))
                    .child(field_label("下次运行", p))
                    .child(div().text_size(px(16.)).font_semibold().text_color(c(p.ink)).child(next_txt))
                    .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child(cadence)),
            )
            .child(
                div()
                    .flex_1()
                    .border_l_1()
                    .border_color(c(p.border))
                    .px(px(18.))
                    .py(px(14.))
                    .v_flex()
                    .gap(px(4.))
                    .child(field_label("生效插槽", p))
                    .child(div().text_size(px(16.)).font_semibold().text_color(c(p.ink)).child(format!("{} 项", self.hot_input_order.len())))
                    .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child("点选或对话管家修改")),
            )
            .child(
                div()
                    .flex_1()
                    .border_l_1()
                    .border_color(c(p.border))
                    .px(px(18.))
                    .py(px(14.))
                    .v_flex()
                    .gap(px(4.))
                    .child(field_label("卡带版本", p))
                    .child(div().text_size(px(16.)).font_semibold().text_color(c(p.ink)).child(rev.to_owned()))
                    .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child("支持零停机热切")),
            )
            .child(
                div()
                    .flex_1()
                    .border_l_1()
                    .border_color(c(p.border))
                    .px(px(18.))
                    .py(px(14.))
                    .v_flex()
                    .gap(px(4.))
                    .child(field_label("今日燃料", p))
                    .child(div().text_size(px(16.)).font_semibold().text_color(c(p.ink)).child(format!("${today_cost:.2}")))
                    .child(
                        div()
                            .mt(px(4.))
                            .h(px(2.5))
                            .w_full()
                            .rounded_full()
                            .bg(c(p.track))
                            .child(div().h_full().w(relative(used_pct)).rounded_full().bg(c(p.accent))),
                    ),
            );

        // Card 1: 下轮策略与插槽（零手填输入框：枚举点选即生效，自由项交由本房管家代改）
        let mut params_card = div()
            .rounded(px(12.))
            .border_1()
            .border_color(c(p.border))
            .bg(c(p.surface))
            .overflow_hidden()
            .v_flex()
            .child(
                div()
                    .px(px(20.))
                    .py(px(16.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .w(px(32.))
                            .h(px(32.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.page))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(lucide_icon("sliders-horizontal", 15.0, p.ink_secondary)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .v_flex()
                            .child(div().text_size(px(14.)).font_semibold().text_color(c(p.ink)).child("下轮策略与插槽"))
                            .child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child("无需手填参数：选项点选即自动生效，其余直接交给右侧管家修改")),
                    )
                    .child(
                        div()
                            .id("cfg-ask-params-ai")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_steward_with_prompt(
                                    "请帮我调整本房间下一轮运行的参数策略：".into(),
                                    window,
                                    cx,
                                );
                            }))
                            .child(btn_outline(Some("sparkles"), "让管家整体调参", p).h(px(28.)).text_size(px(12.))),
                    ),
            );

        if !presets.is_empty() {
            params_card = params_card.child(
                div()
                    .px(px(20.))
                    .py(px(14.))
                    .bg(c(p.rail))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .children(presets.iter().enumerate().map(|(pi, pr)| {
                        let pname = pr["name"]
                            .as_str()
                            .or_else(|| pr["id"].as_str())
                            .unwrap_or("预设")
                            .to_owned();
                        let pdesc = pr["purpose"]
                            .as_str()
                            .or_else(|| pr["description"].as_str())
                            .unwrap_or("一键套用整套参数预设")
                            .to_owned();
                        let pr_c = pr.clone();
                        div()
                            .id(SharedString::from(format!("cfg-pre-{pi}")))
                            .flex_1()
                            .min_w(px(180.))
                            .cursor_pointer()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.surface))
                            .p(px(12.))
                            .v_flex()
                            .gap(px(4.))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.apply_preset_to_room(&pr_c, true, window, cx);
                            }))
                            .child(div().truncate().text_size(px(13.)).font_medium().text_color(c(p.ink)).child(pname))
                            .child(div().truncate().text_size(px(11.5)).text_color(c(p.ink_muted)).child(pdesc))
                    })),
            );
        }

        for key in &self.hot_input_order {
            if let Some(ent) = self.hot_inputs.get(key) {
                let meta = card_inputs.iter().find(|x| x["key"].as_str() == Some(key.as_str()));
                let lbl = meta
                    .and_then(|x| x["label"].as_str())
                    .unwrap_or(key)
                    .to_owned();
                let help = meta
                    .and_then(|x| x["description"].as_str().or_else(|| x["help"].as_str()))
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
                let pretty_val = choices
                    .iter()
                    .find(|(v, _)| v == &cur_val)
                    .map(|(_, cl)| cl.clone())
                    .unwrap_or_else(|| crate::human_view::human_scalar_value(key, &cur_val, None));
                let ent_c = ent.clone();
                let lbl_ai = lbl.clone();
                let cur_ai = pretty_val.clone();
                let mut right_ctrl = div()
                    .h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .max_w(px(240.))
                            .truncate()
                            .px(px(10.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(c(p.recess))
                            .text_size(px(12.))
                            .text_color(c(p.ink_secondary))
                            .child(pretty_val),
                    );
                if choices.is_empty() {
                    right_ctrl = right_ctrl.child(
                        div()
                            .id(SharedString::from(format!("cfg-ai-{key}")))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_steward_with_prompt(
                                    format!("帮我把本房间的「{lbl_ai}」（当前：{cur_ai}）修改为："),
                                    window,
                                    cx,
                                );
                            }))
                            .child(
                                btn_outline(Some("sparkles"), "让管家改", p)
                                    .h(px(26.))
                                    .px(px(9.))
                                    .text_size(px(11.5)),
                            ),
                    );
                }

                let mut row_box = div()
                    .px(px(20.))
                    .py(px(12.))
                    .border_t_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .v_flex()
                                    .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child(lbl))
                                    .when(!help.is_empty(), |d| {
                                        d.child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child(help))
                                    }),
                            )
                            .child(right_ctrl),
                    );
                if !choices.is_empty() {
                    let mut chips_wrap = div().flex().flex_wrap().gap(px(6.));
                    for (ci, (val, clbl)) in choices.into_iter().enumerate() {
                        let sel = val == cur_val;
                        let eb = ent_c.clone();
                        chips_wrap = chips_wrap.child(
                            div()
                                .id(SharedString::from(format!("cfg-ch-{key}-{ci}")))
                                .cursor_pointer()
                                .px(px(9.))
                                .py(px(3.))
                                .rounded(px(5.))
                                .bg(c(if sel { p.accent_soft } else { p.recess }))
                                .border_1()
                                .border_color(c(if sel { p.accent_border } else { p.border }))
                                .text_size(px(11.5))
                                .text_color(c(if sel { p.accent } else { p.ink_secondary }))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    eb.update(cx, |s, cx| s.set_value(val.clone(), window, cx));
                                    this.save_hot_inputs(cx);
                                }))
                                .child(clbl),
                        );
                    }
                    row_box = row_box.child(chips_wrap);
                }
                params_card = params_card.child(row_box);
            }
        }

        // Card 2: 24h 自动排程与联动（零手填秒数/小时框，全部改为一键档位胶囊 + 让管家定制）
        let every_secs = self.edit_interval_input.read(cx).value().parse::<u64>().unwrap_or(3600);
        let cur_daily = self.edit_daily_input.read(cx).value().trim().to_owned();
        let quick_schedules: [(&str, &str, Option<u64>, Option<&str>); 7] = [
            ("手动触发", "manual", None, None),
            ("每 15 分钟", "interval", Some(900), None),
            ("每 1 小时", "interval", Some(3600), None),
            ("每 6 小时", "interval", Some(21600), None),
            ("每 24 小时", "interval", Some(86400), None),
            ("每日 08:00", "daily_at", None, Some("08:00")),
            ("每日 20:00", "daily_at", None, Some("20:00")),
        ];
        let schedule_card = div()
            .rounded(px(12.))
            .border_1()
            .border_color(c(p.border))
            .bg(c(p.surface))
            .overflow_hidden()
            .v_flex()
            .child(
                div()
                    .px(px(20.))
                    .py(px(16.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .w(px(32.))
                            .h(px(32.))
                            .rounded(px(8.))
                            .border_1()
                            .border_color(c(p.border))
                            .bg(c(p.page))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(lucide_icon("activity", 15.0, p.ink_secondary)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .v_flex()
                            .child(div().text_size(px(14.)).font_semibold().text_color(c(p.ink)).child("24h 自动排程与联动"))
                            .child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child("点击频率即刻生效，复杂周期直接跟管家说")),
                    )
                    .child(
                        div()
                            .id("cfg-ask-sched-ai")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_steward_with_prompt(
                                    "帮我定制本房间的自动排程与停机策略（例如每天几点运行、跑满几轮停机）：".into(),
                                    window,
                                    cx,
                                );
                            }))
                            .child(btn_outline(Some("sparkles"), "让管家定制排程", p).h(px(28.)).text_size(px(12.))),
                    ),
            )
            .child(
                div()
                    .px(px(20.))
                    .py(px(14.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .children(quick_schedules.into_iter().enumerate().map(|(si, (lbl, tk, secs, dt))| {
                                let act = self.edit_trigger_kind == tk
                                    && match (secs, dt) {
                                        (Some(sv), _) => every_secs == sv,
                                        (_, Some(dv)) => cur_daily == dv,
                                        _ => true,
                                    };
                                div()
                                    .id(SharedString::from(format!("cfg-qsched-{si}")))
                                    .cursor_pointer()
                                    .px(px(11.))
                                    .py(px(5.))
                                    .rounded(px(6.))
                                    .bg(c(if act { p.accent_soft } else { p.recess }))
                                    .border_1()
                                    .border_color(c(if act { p.accent_border } else { p.border }))
                                    .text_size(px(12.))
                                    .font_medium()
                                    .text_color(c(if act { p.accent } else { p.ink_secondary }))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.apply_quick_schedule(tk, secs, dt, window, cx);
                                    }))
                                    .child(lbl)
                            })),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(11.))
                            .text_color(c(p.ink_muted))
                            .child("今日排程节奏")
                            .child(format!(
                                "当前计划：{}",
                                if self.edit_trigger_kind == "interval" && every_secs > 0 {
                                    format!("每 {} 分钟 · 约 {} 次/天", (every_secs / 60).max(1), (86400 / every_secs).min(96))
                                } else if self.edit_trigger_kind == "daily_at" {
                                    format!("每日 {} 执行 1 次", if cur_daily.is_empty() { "08:00" } else { &cur_daily })
                                } else {
                                    "仅手动或对话触发".into()
                                }
                            )),
                    ),
            )
            .child(
                div()
                    .min_h(px(56.))
                    .px(px(20.))
                    .py(px(12.))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .v_flex()
                            .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child("成品联动"))
                            .child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child("本房完成后自动唤醒指定下游房间")),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap(px(6.))
                            .children(
                                std::iter::once((String::new(), "不联动".to_owned()))
                                    .chain(
                                        self.instances
                                            .iter()
                                            .filter(|x| x["id"].as_str() != inst["id"].as_str())
                                            .take(3)
                                            .map(|x| {
                                                (
                                                    x["id"].as_str().unwrap_or("").to_owned(),
                                                    x["name"].as_str().unwrap_or("房间").chars().take(6).collect(),
                                                )
                                            }),
                                    )
                                    .enumerate()
                                    .map(|(wi, (tid, tlbl))| {
                                        let act = self.edit_wake_target == tid;
                                        div()
                                            .id(SharedString::from(format!("cfg-wake-{wi}")))
                                            .cursor_pointer()
                                            .px(px(8.))
                                            .py(px(4.))
                                            .rounded(px(5.))
                                            .bg(c(if act { p.accent_soft } else { p.recess }))
                                            .border_1()
                                            .border_color(c(if act { p.accent_border } else { p.border }))
                                            .text_size(px(11.5))
                                            .text_color(c(if act { p.accent } else { p.ink_muted }))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.edit_wake_target = tid.clone();
                                                this.save_trigger_settings(cx);
                                            }))
                                            .child(tlbl)
                                    }),
                            ),
                    ),
            );

        // Card 3: 看门狗、燃料油表与零停机版本槽（直接展开、无需手填与多余保存按钮）
        let adv_card = div()
            .rounded(px(12.))
            .border_1()
            .border_color(c(p.border))
            .bg(c(p.surface))
            .overflow_hidden()
            .v_flex()
            .child(
                div()
                    .px(px(20.))
                    .py(px(14.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .v_flex()
                            .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child("自动看门狗与异常复盘"))
                            .child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child("连续空转或异常时自动触发本房管家诊断")),
                    )
                    .child(
                        div()
                            .id("cfg-wd-tog")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.wd_enabled = !this.wd_enabled;
                                this.save_watchdog_settings(cx);
                            }))
                            .child(toggle_pill(self.wd_enabled, p)),
                    ),
            )
            .child(self.render_room_budget_and_release_card(detail, cx));

        // 删除房间
        let danger_sec = div()
            .mt(px(12.))
            .pt(px(20.))
            .border_t_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .v_flex()
                    .child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child("删除房间"))
                    .child(div().mt(px(2.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child("产出与历史记录会一并移除，卡带保留在卡带库。")),
            )
            .child(if self.delete_confirm_armed {
                div()
                    .h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("cfg-del-cancel")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.delete_confirm_armed = false;
                                cx.notify();
                            }))
                            .child(btn_outline(None, "取消", p).h(px(28.))),
                    )
                    .child(
                        div()
                            .id("cfg-del-exec")
                            .cursor_pointer()
                            .h(px(28.))
                            .px(px(12.))
                            .rounded(px(6.))
                            .bg(c(p.err_soft))
                            .border_1()
                            .border_color(c(p.err_border))
                            .h_flex()
                            .items_center()
                            .text_size(px(12.))
                            .font_medium()
                            .text_color(c(p.err))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.delete_current_instance(cx);
                            }))
                            .child("确认删除"),
                    )
            } else {
                div().child(
                    div()
                        .id("cfg-del-arm")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.delete_confirm_armed = true;
                            cx.notify();
                        }))
                        .child(btn_outline(None, "删除房间", p).h(px(28.)).text_size(px(12.))),
                )
            });

        let right_scroll = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(
                div()
                    .size_full()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(800.))
                            .mx_auto()
                            .px(px(40.))
                            .pt(px(28.))
                            .pb(px(56.))
                            .v_flex()
                            .gap(px(20.))
                            .child(estimate_strip)
                            .child(params_card)
                            .child(schedule_card)
                            .child(adv_card)
                            .child(danger_sec),
                    )
                    .overflow_y_scrollbar(),
            );

        div()
            .size_full()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(right_scroll)
    }

    /// 1:1 渲染 `LogsTab.tsx`（绑定真实 `detail["logs"]`、`detail["memory"]["rounds"]` 与 `detail["effective_policy"]`）。
    pub fn render_logs_tab(&self, detail: &Value, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let raw_logs = detail["logs"].as_array().cloned().unwrap_or_default();
        let rounds = detail["memory"]["rounds"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let policy_val = &detail["effective_policy"];

        // 构造真实日志条目（倒序最新在前）
        let mut all_logs: Vec<(String, &'static str, String, String, Value)> = raw_logs
            .iter()
            .rev()
            .map(|l| {
                let ts = l["timestamp_epoch"]
                    .as_u64()
                    .map(format_epoch_short)
                    .unwrap_or_else(|| "—".into());
                let kind = l["kind"].as_str().unwrap_or("info").to_owned();
                let msg = l["message"].as_str().unwrap_or("").to_owned();
                let kl = kind.to_lowercase();
                let lv = if ["error", "fail", "denied", "unknown", "hold"]
                    .iter()
                    .any(|kw| kl.contains(kw))
                {
                    "error"
                } else if kl.contains("warn") || kl.contains("miss") || kl.contains("watchdog") {
                    "warn"
                } else {
                    "info"
                };
                (ts, lv, msg, kind, l.clone())
            })
            .collect();

        // 若 logs 为空则兜底从 rounds 展示摘要
        if all_logs.is_empty() {
            for r in rounds.iter().rev() {
                let ts = r["timestamp_epoch"]
                    .as_u64()
                    .map(format_epoch_short)
                    .unwrap_or_else(|| "—".into());
                let st = r["status"].as_str().unwrap_or("succeeded");
                let lv = if st == "succeeded" { "info" } else { "error" };
                let msg = if st == "succeeded" {
                    extract_round_headline(r)
                } else {
                    r["error_message"].as_str().unwrap_or("执行异常").to_owned()
                };
                let rid = r["round_id"].as_str().unwrap_or("round").to_owned();
                all_logs.push((ts, lv, msg, rid, r.clone()));
            }
        }

        let err_cnt = all_logs.iter().filter(|r| r.1 != "info").count();
        let filtered: Vec<_> = all_logs
            .iter()
            .filter(|r| match self.log_filter {
                LogFilter::All | LogFilter::Round => true,
                LogFilter::Error => r.1 != "info",
            })
            .cloned()
            .collect();
        let cap = if self.log_show_all { filtered.len() } else { 120.min(filtered.len()) };
        let shown = &filtered[..cap];

        let sel_idx = self.selected_log_idx.min(shown.len().saturating_sub(1));
        let sel_row = shown.get(sel_idx).cloned();

        // 52px 工具栏
        let toolbar = div()
            .h(px(52.))
            .flex_shrink_0()
            .px(px(24.))
            .border_b_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .h(px(32.))
                    .p(px(2.))
                    .rounded(px(8.))
                    .bg(c(p.recess))
                    .border_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .gap(px(2.))
                    .children(
                        [
                            (LogFilter::All, "全部", all_logs.len()),
                            (LogFilter::Error, "异常", err_cnt),
                            (LogFilter::Round, "按轮次", rounds.len()),
                        ]
                        .into_iter()
                        .map(|(f, lbl, cnt)| {
                            let act = self.log_filter == f;
                            div()
                                .id(SharedString::from(format!("rtlog-f-{lbl}")))
                                .cursor_pointer()
                                .h(px(26.))
                                .px(px(10.))
                                .rounded(px(6.))
                                .bg(c(if act { p.surface } else { p.recess }))
                                .when(act, |d| d.border_1().border_color(c(p.border)))
                                .h_flex()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(12.))
                                .font_medium()
                                .text_color(c(if act { p.ink } else { p.ink_muted }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.log_filter = f;
                                    this.selected_log_idx = 0;
                                    cx.notify();
                                }))
                                .child(lbl)
                                .child(div().text_size(px(11.)).text_color(c(p.ink_muted)).child(cnt.to_string()))
                        }),
                    ),
            )
            .child(
                div()
                    .ml_auto()
                    .h_flex()
                    .items_center()
                    .gap(px(14.))
                    .text_size(px(11.5))
                    .text_color(c(p.ink_muted))
                    .child(format!("共 {} 条", all_logs.len()))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap(px(5.))
                            .child(dot(p.err))
                            .child(format!("异常 {err_cnt}")),
                    )
                    .child(div().w(px(1.)).h(px(16.)).bg(c(p.border)))
                    .child(
                        div()
                            .id("rtlog-follow")
                            .cursor_pointer()
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .text_color(c(p.ink_secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.log_follow = !this.log_follow;
                                cx.notify();
                            }))
                            .child("实时跟随")
                            .child(toggle_pill(self.log_follow, p)),
                    ),
            );

        // 左侧表（按轮次视图 或 日志行视图）
        let table = if self.log_filter == LogFilter::Round {
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .v_flex()
                .child(
                    div()
                        .h(px(36.))
                        .flex_shrink_0()
                        .px(px(24.))
                        .border_b_1()
                        .border_color(c(p.border))
                        .h_flex()
                        .items_center()
                        .gap(px(12.))
                        .text_size(px(11.))
                        .font_medium()
                        .text_color(c(p.ink_muted))
                        .child(div().w(px(90.)).child("轮次"))
                        .child(div().w(px(110.)).child("时间"))
                        .child(div().flex_1().child("摘要"))
                        .child(div().w(px(64.)).flex().justify_end().child("耗时"))
                        .child(div().w(px(72.)).flex().justify_end().child("状态")),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(
                            div()
                                .size_full()
                                .v_flex()
                                .children(rounds.iter().enumerate().rev().map(|(ri, r)| {
                                    let rid = r["round_id"].as_str().unwrap_or("r").to_owned();
                                    let ts = r["timestamp_epoch"].as_u64().map(format_epoch_short).unwrap_or_else(|| "—".into());
                                    let dur = r["duration_ms"].as_u64().map(format_duration_ms).unwrap_or_else(|| "—".into());
                                    let ok = r["status"].as_str() == Some("succeeded");
                                    let head = extract_round_headline(r);
                                    div()
                                        .id(SharedString::from(format!("rtlog-rd-{ri}")))
                                        .cursor_pointer()
                                        .h(px(44.))
                                        .px(px(24.))
                                        .border_b_1()
                                        .border_color(c(p.line_soft))
                                        .h_flex()
                                        .items_center()
                                        .gap(px(12.))
                                        .text_size(px(12.))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.selected_round_idx = ri;
                                            this.room_tab = RoomTab::Outputs;
                                            cx.notify();
                                        }))
                                        .child(div().w(px(90.)).truncate().text_color(c(p.ink)).child(rid))
                                        .child(div().w(px(110.)).text_color(c(p.ink_muted)).child(ts))
                                        .child(div().flex_1().min_w_0().truncate().text_color(c(p.ink_secondary)).child(head))
                                        .child(div().w(px(64.)).flex().justify_end().text_color(c(p.ink_muted)).child(dur))
                                        .child(
                                            div()
                                                .w(px(72.))
                                                .h_flex()
                                                .justify_end()
                                                .items_center()
                                                .gap(px(5.))
                                                .text_color(c(if ok { p.ink_secondary } else { p.warn }))
                                                .child(dot(if ok { p.ok } else { p.warn }))
                                                .child(if ok { "已完成" } else { "异常" }),
                                        )
                                }))
                                .overflow_y_scrollbar(),
                        ),
                )
        } else {
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .v_flex()
                .child(
                    div()
                        .h(px(36.))
                        .flex_shrink_0()
                        .px(px(24.))
                        .border_b_1()
                        .border_color(c(p.border))
                        .h_flex()
                        .items_center()
                        .gap(px(12.))
                        .text_size(px(11.))
                        .font_medium()
                        .text_color(c(p.ink_muted))
                        .child(div().w(px(96.)).child("时间"))
                        .child(div().w(px(56.)).child("级别"))
                        .child(div().flex_1().child("内容"))
                        .child(div().w(px(120.)).child("类型")),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(
                            div()
                                .size_full()
                                .v_flex()
                                .when(shown.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .py(px(48.))
                                            .text_center()
                                            .text_size(px(12.5))
                                            .text_color(c(p.ink_muted))
                                            .child("暂无符合条件的运行记录"),
                                    )
                                })
                                .children(shown.iter().enumerate().map(|(idx, (ts, lv, msg, kind, _))| {
                                    let on = idx == sel_idx;
                                    let (lv_lbl, lv_col) = match *lv {
                                        "error" => ("错误", p.err),
                                        "warn" => ("提醒", p.warn),
                                        _ => ("信息", p.ink_muted),
                                    };
                                    div()
                                        .id(SharedString::from(format!("rtlog-row-{idx}")))
                                        .relative()
                                        .cursor_pointer()
                                        .h(px(40.))
                                        .px(px(24.))
                                        .border_b_1()
                                        .border_color(c(p.line_soft))
                                        .bg(c(if on { p.surface } else { p.page }))
                                        .h_flex()
                                        .items_center()
                                        .gap(px(12.))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.selected_log_idx = idx;
                                            cx.notify();
                                        }))
                                        .when(on, |d| {
                                            d.child(div().absolute().left(px(0.)).top(px(12.)).child(lav_pill(16.0, p.lav)))
                                        })
                                        .child(div().w(px(96.)).text_size(px(11.5)).text_color(c(p.ink_muted)).child(ts.clone()))
                                        .child(
                                            div()
                                                .w(px(56.))
                                                .h_flex()
                                                .items_center()
                                                .gap(px(5.))
                                                .text_size(px(11.5))
                                                .text_color(c(lv_col))
                                                .child(dot(lv_col))
                                                .child(lv_lbl),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .text_size(px(12.5))
                                                .text_color(c(if *lv == "info" { p.ink_secondary } else { p.ink }))
                                                .child(msg.clone()),
                                        )
                                        .child(div().w(px(120.)).truncate().text_size(px(11.5)).text_color(c(p.ink_muted)).child(kind.clone()))
                                }))
                                .overflow_y_scrollbar(),
                        ),
                )
        };

        // 真实权限边界字段解析
        let extract_arr = |k: &str| -> Vec<String> {
            policy_val[k]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                .unwrap_or_default()
        };
        let editable = extract_arr("editable_inputs");
        let locked = extract_arr("locked_inputs");
        let allowed_ops = extract_arr("allowed_steward_actions");

        // 右侧 320px 日志详情检验器 + 真实权限边界
        let inspector = div()
            .w(px(320.))
            .flex_shrink_0()
            .h_full()
            .border_l_1()
            .border_color(c(p.border))
            .bg(c(p.rail))
            .v_flex()
            .child(
                div()
                    .h(px(36.))
                    .flex_shrink_0()
                    .px(px(18.))
                    .border_b_1()
                    .border_color(c(p.border))
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(12.5)).font_semibold().text_color(c(p.ink)).child("日志详情"))
                    .when_some(sel_row.as_ref(), |d, row| {
                        let (lbl, col) = match row.1 {
                            "error" => ("错误", p.err),
                            "warn" => ("提醒", p.warn),
                            _ => ("信息", p.ink_muted),
                        };
                        d.child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap(px(5.))
                                .text_size(px(11.5))
                                .text_color(c(col))
                                .child(dot(col))
                                .child(lbl),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .size_full()
                            .px(px(18.))
                            .py(px(16.))
                            .v_flex()
                            .gap(px(14.))
                            .when_some(sel_row, |d, (ts, lv, msg, kind, _raw_val)| {
                                let kind_diag = kind.clone();
                                let msg_diag = msg.clone();
                                let msg_ask = msg.clone();
                                let ts_ask = ts.clone();
                                d.child(div().text_size(px(13.)).font_medium().text_color(c(p.ink)).child(msg))
                                    .child(
                                        div()
                                            .rounded(px(8.))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .bg(c(p.surface))
                                            .v_flex()
                                            .children([("发生时间", ts), ("事件类型", kind)].into_iter().enumerate().map(|(ki, (k, v))| {
                                                div()
                                                    .h(px(34.))
                                                    .px(px(12.))
                                                    .when(ki > 0, |x| x.border_t_1().border_color(c(p.border)))
                                                    .h_flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .text_size(px(12.))
                                                    .child(div().text_color(c(p.ink_muted)).child(k))
                                                    .child(div().truncate().text_color(c(p.ink_secondary)).child(v))
                                            })),
                                    )
                                    .child(
                                        div()
                                            .rounded(px(8.))
                                            .border_1()
                                            .border_color(c(if lv != "info" { p.warn_border } else { p.border }))
                                            .bg(c(p.surface))
                                            .p(px(12.))
                                            .v_flex()
                                            .gap(px(8.))
                                            .child(
                                                div()
                                                    .h_flex()
                                                    .items_center()
                                                    .gap(px(6.))
                                                    .text_size(px(11.5))
                                                    .text_color(c(p.ink_muted))
                                                    .child(lucide_icon("sparkles", 13.0, p.accent))
                                                    .child(if lv != "info" { "管家异常诊断" } else { "让管家解读这条记录" }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(c(p.ink_secondary))
                                                    .child(if lv != "info" {
                                                        "交给本房管家定位原因，并直接生成修复提案。"
                                                    } else {
                                                        "想看背后跑了什么或需要微调策略？直接问本房管家。"
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .id("rtlog-ask-st")
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                        if lv != "info" {
                                                            this.ask_steward_diagnose_round(
                                                                kind_diag.clone(),
                                                                String::new(),
                                                                msg_diag.clone(),
                                                                window,
                                                                cx,
                                                            );
                                                        } else {
                                                            this.open_steward_with_prompt(
                                                                format!("帮我用白话解释一下 {ts_ask} 这条记录「{msg_ask}」的具体情况："),
                                                                window,
                                                                cx,
                                                            );
                                                        }
                                                    }))
                                                    .child(
                                                        btn_outline(
                                                            Some("sparkles"),
                                                            if lv != "info" { "交给本房管家修复" } else { "问本房管家" },
                                                            p,
                                                        )
                                                        .w_full()
                                                        .h(px(28.))
                                                        .text_size(px(12.)),
                                                    ),
                                            ),
                                    )
                            })
                            .overflow_y_scrollbar(),
                    ),
            )
            // 底部真实权限边界（effective_policy）
            .child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .child(
                        div()
                            .id("rtlog-policy-tog")
                            .cursor_pointer()
                            .h(px(42.))
                            .px(px(18.))
                            .h_flex()
                            .items_center()
                            .gap(px(8.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.policy_expanded = !this.policy_expanded;
                                cx.notify();
                            }))
                            .child(lucide_icon("shield-check", 14.0, p.ink_muted))
                            .child(div().text_size(px(12.5)).font_medium().text_color(c(p.ink)).child("权限边界"))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(c(p.ink_muted))
                                    .child(format!("{} 可调 · {} 锁定", editable.len(), locked.len())),
                            )
                            .child(div().ml_auto().child(lucide_icon(if self.policy_expanded { "chevron-down" } else { "chevron-up" }, 13.5, p.ink_muted))),
                    )
                    .when(self.policy_expanded, |d| {
                        d.child(
                            div()
                                .px(px(18.))
                                .pb(px(14.))
                                .v_flex()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(c(p.ink_secondary))
                                        .child(format!("开放参数：{}", if editable.is_empty() { "无".into() } else { editable.join(" · ") })),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(c(p.ink_muted))
                                        .child(format!("锁定字段：{}", if locked.is_empty() { "无".into() } else { locked.join(" · ") })),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(c(p.ink_secondary))
                                        .child(format!("授权动作：{}", if allowed_ops.is_empty() { "默认只读".into() } else { allowed_ops.join(" · ") })),
                                ),
                        )
                    }),
            );

        div()
            .size_full()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .v_flex()
            .child(toolbar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .child(table)
                    .child(inspector),
            )
    }
}
