//! 1:1 还原 GitHub origin/main `desktop/ui/author_canvas_impl.js` 动态 DAG 链路画布（修复拓扑布局、比例缩放字体、端口对齐、节点拖拽、真实内容 Fit、外挂仓类型识别、深色适配与零遮挡底栏）。

use crate::author_app::AuthorDeskApp;
use crate::author_app::state::{AuthorDockTab, AuthorModal};
use crate::contract::compact_keyword_chips;
use crate::runtime_app::state::format_duration_ms;
use crate::theme::c;
use crate::widgets::{icon_label, lucide_icon, status_dot};
use gpui_kit::component::StyledExt;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Bounds, Context, Div, Hsla, InteractiveElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, PathBuilder, Pixels, ScrollDelta, ScrollEvent,
    SharedString, Size, StatefulInteractiveElement, Styled, canvas, div, fill, point, px,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

const NODE_W: f32 = 336.0;
const PORT_Y: f32 = 52.0;
const COL_STEP_X: f32 = 446.0;
const ROW_STEP_Y: f32 = 340.0;
const VAULT_GAP: f32 = 20.0;
const VAULT_H: f32 = 112.0;

/// 严格等比缩放的画布内联徽章（支持可选 Lucide 矢量图标，杜绝缩小/放大时变形）。
fn scaled_badge(
    text: impl Into<SharedString>,
    fg: u32,
    bg_hex: u32,
    border_hex: u32,
    s: f32,
) -> Div {
    div()
        .flex_shrink_0()
        .px(px(6.5 * s))
        .py(px(1.8 * s))
        .rounded(px(4.5 * s))
        .bg(c(bg_hex))
        .border_1()
        .border_color(c(border_hex))
        .text_size(px(10.0 * s))
        .line_height(px(13.5 * s))
        .text_color(c(fg))
        .child(text.into())
}

fn scaled_icon_badge(
    icon_name: &'static str,
    text: impl Into<SharedString>,
    fg: u32,
    bg_hex: u32,
    border_hex: u32,
    s: f32,
) -> Div {
    div()
        .flex_shrink_0()
        .px(px(6.0 * s))
        .py(px(1.8 * s))
        .rounded(px(4.5 * s))
        .bg(c(bg_hex))
        .border_1()
        .border_color(c(border_hex))
        .h_flex()
        .items_center()
        .gap(px(3.5 * s))
        .text_size(px(10.0 * s))
        .line_height(px(13.5 * s))
        .text_color(c(fg))
        .child(lucide_icon(icon_name, 10.0 * s, fg))
        .child(text.into())
}

#[derive(Clone, Debug)]
struct DagEdge {
    from_idx: usize,
    to_idx: usize,
    from_id: String,
    is_skip: bool,
    is_wrap: bool,
    is_bypass: bool,
}

#[derive(Clone, Debug)]
struct LayoutNode {
    idx: usize,
    x: f32,
    y: f32,
    est_h: f32,
}

#[derive(Clone, Debug)]
struct VaultGeom {
    step_idx: usize,
    kind: String,
    vault: Value,
}

#[derive(Clone)]
struct PaintEdge {
    sx: f32,
    sy: f32,
    tx: f32,
    ty: f32,
    is_skip: bool,
    is_wrap: bool,
    is_bypass: bool,
    skip_slot: usize,
    active: bool,
    has_gate: bool,
}

impl AuthorDeskApp {
    /// 平滑将画布视野对准指定步骤索引。
    pub fn focus_canvas_on_step(&mut self, idx: usize) {
        let (nodes, _, _) = self.compute_dag_geometry();
        if let Some(n) = nodes.get(idx) {
            let s = self.canvas_scale;
            self.canvas_tx = (380.0 - n.x * s).min(48.0);
            self.canvas_ty = (86.0 - n.y * s).min(64.0);
        }
    }

    /// 以指定画布局部锚点进行等比缩放（严格锁死鼠标/视口中心，不抖动不变形）。
    pub fn zoom_canvas_at(&mut self, new_scale: f32, anchor_local_x: f32, anchor_local_y: f32) {
        let old_s = self.canvas_scale;
        let new_s = new_scale.clamp(0.35, 1.80);
        if (new_s - old_s).abs() < 0.0001 {
            return;
        }
        self.canvas_tx = anchor_local_x - (anchor_local_x - self.canvas_tx) * (new_s / old_s);
        self.canvas_ty = anchor_local_y - (anchor_local_y - self.canvas_ty) * (new_s / old_s);
        self.canvas_scale = new_s;
    }

    /// 真实内容包围盒自适应缩放（全程严格等比，节点绝不因缩放改变结构或比例）。
    pub fn fit_canvas_to_content(&mut self) {
        let (vw, vh) = self.canvas_viewport_size;
        let avail_w = if vw > 200.0 {
            (vw - 44.0).max(320.0)
        } else if self.prefs.author_agent_open {
            980.0
        } else {
            1340.0
        };
        let avail_h = if vh > 140.0 {
            (vh - 64.0).max(220.0)
        } else {
            440.0
        };

        // 尚未被用户手动锁定布局时，根据真实视口智能判定横排 vs 蛇形一屏全览
        if !self.canvas_layout_manual && self.metro_nodes.len() >= 5 {
            let horiz_span = ((self.metro_nodes.len().saturating_sub(1)) as f32) * COL_STEP_X + NODE_W + 64.0;
            let horiz_fit = avail_w / horiz_span;
            self.canvas_serpentine = horiz_fit < 0.72;
        }

        let (nodes, _, vaults) = self.compute_dag_geometry();
        if nodes.is_empty() {
            self.canvas_scale = 0.90;
            self.canvas_tx = 32.0;
            self.canvas_ty = 52.0;
            return;
        }
        let min_x = nodes.iter().map(|n| n.x).fold(f32::MAX, f32::min);
        let max_x = nodes.iter().map(|n| n.x + NODE_W).fold(f32::MIN, f32::max);
        let min_y = nodes.iter().map(|n| n.y).fold(f32::MAX, f32::min);
        let max_y = nodes
            .iter()
            .map(|n| {
                let v_cnt = vaults.iter().filter(|vg| vg.step_idx == n.idx).count() as f32;
                let v_extra = if v_cnt > 0.0 {
                    v_cnt * (VAULT_GAP + VAULT_H) + 28.0
                } else {
                    24.0
                };
                n.y + n.est_h + v_extra
            })
            .fold(f32::MIN, f32::max);
        let span_x = (max_x - min_x).max(NODE_W);
        let span_y = (max_y - min_y).max(220.0);
        let min_scale = if self.canvas_serpentine { 0.40 } else { 0.50 };
        let fit_s = (avail_w / (span_x + 48.0))
            .min(avail_h / (span_y + 36.0))
            .clamp(min_scale, 1.05);
        self.canvas_scale = fit_s;
        let scaled_w = span_x * fit_s;
        let scaled_h = span_y * fit_s;
        let offset_x = ((avail_w - scaled_w) * 0.5).max(16.0);
        let offset_y = ((avail_h - scaled_h) * 0.35).max(14.0);
        self.canvas_tx = 22.0 + offset_x - min_x * fit_s;
        self.canvas_ty = 26.0 + offset_y - min_y * fit_s;
    }

    /// 计算真实拓扑 DAG 坐标、声明依赖边与下挂外挂仓信息（统一 1:1 世界坐标系，渲染时全部线性等比缩放，彻底杜绝节点变形与行间压盖）。
    fn compute_dag_geometry(&self) -> (Vec<LayoutNode>, Vec<DagEdge>, Vec<VaultGeom>) {
        let steps_xray = self
            .xray_json
            .as_ref()
            .and_then(|x| x.get("steps").filter(|v| v.is_object()).or_else(|| x["slots"].get("steps")));
        let all_vaults = self
            .xray_json
            .as_ref()
            .and_then(|x| x["attached_vaults"].as_array().or_else(|| x["vaults"].as_array()))
            .cloned()
            .unwrap_or_default();
        let active_preset = self.current_preset_value();

        let id_to_idx: HashMap<&str, usize> = self
            .metro_nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect();

        // 1. 提取 card.json 真实 step -> step 声明依赖边；仅当某节点没有任何声明上游时才兜底连前一节点
        let mut edges: Vec<DagEdge> = Vec::new();
        let mut seen_edges: HashSet<(usize, usize)> = HashSet::new();
        let mut parents: Vec<Vec<usize>> = vec![Vec::new(); self.metro_nodes.len()];
        if let Some(arr) = self.card_json["steps"].as_array() {
            for (to_idx, st) in arr.iter().enumerate() {
                if to_idx >= self.metro_nodes.len() {
                    break;
                }
                if let Some(args) = st["args"].as_object() {
                    for val in args.values() {
                        if let Some(from_id) = val.get("step").and_then(Value::as_str) {
                            if let Some(&from_idx) = id_to_idx.get(from_id) {
                                if from_idx < to_idx && seen_edges.insert((from_idx, to_idx)) {
                                    parents[to_idx].push(from_idx);
                                    let skipped_target = active_preset
                                        .and_then(|pr| pr["steps"][&self.metro_nodes[to_idx].id]["enabled"].as_bool())
                                        == Some(false);
                                    edges.push(DagEdge {
                                        from_idx,
                                        to_idx,
                                        from_id: from_id.to_owned(),
                                        is_skip: to_idx > from_idx + 1,
                                        is_wrap: false,
                                        is_bypass: skipped_target,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
        // 仅对没有显式声明上游的后续步骤补默认链（避免强行伪造平行分支之间的假边）
        for to_idx in 1..self.metro_nodes.len() {
            if parents[to_idx].is_empty() && seen_edges.insert((to_idx - 1, to_idx)) {
                parents[to_idx].push(to_idx - 1);
                edges.push(DagEdge {
                    from_idx: to_idx - 1,
                    to_idx,
                    from_id: self.metro_nodes[to_idx - 1].id.clone(),
                    is_skip: false,
                    is_wrap: false,
                    is_bypass: false,
                });
            }
        }

        // 2. 按 100% 世界坐标精确估算每个节点高度（因为所有字号/间距严格线性乘以 s，任意缩放下绝不压盖、绝不变形）
        let preset_stop_after = active_preset
            .and_then(|pr| pr["stop_after"].as_str())
            .unwrap_or("");
        let est_heights: Vec<f32> = self
            .metro_nodes
            .iter()
            .map(|node| {
                let meta = steps_xray.and_then(|m| m.get(&node.id));
                let sum_len = meta.and_then(|m| m["summary"].as_str()).map(|s| s.chars().count()).unwrap_or(0);
                let gui_len = meta.and_then(|m| m["vibe_guidance"].as_str()).map(|s| s.chars().count()).unwrap_or(0);
                let step_cfg = active_preset.and_then(|pr| pr["steps"].get(&node.id));
                let has_tags = preset_stop_after == node.id
                    || step_cfg.and_then(|sc| sc["enabled"].as_bool()) == Some(false)
                    || step_cfg.and_then(|sc| sc["mode"].as_str()).is_some_and(|s| !s.is_empty())
                    || step_cfg.and_then(|sc| sc["guidance"].as_str()).is_some_and(|s| !s.trim().is_empty())
                    || meta.and_then(|m| m["human_relay"].as_bool()).unwrap_or(false)
                    || meta.and_then(|m| m["kind"].as_str()) == Some("human_relay");
                let mut h = 112.0;
                if has_tags {
                    h += 24.0;
                }
                if sum_len > 0 {
                    h += ((sum_len as f32 / 22.0).ceil().clamp(1.0, 6.0)) * 16.5 + 10.0;
                }
                if gui_len > 0 {
                    h += ((gui_len as f32 / 21.0).ceil().clamp(1.0, 5.0)) * 16.0 + 18.0;
                }
                if !node.bound_input_keys.is_empty() {
                    h += 16.0 + (node.bound_input_keys.len() as f32) * 44.0;
                }
                h
            })
            .collect();

        // 3. 真实拓扑深度列/并行行布局（横向 DAG）或 3 列蛇形地图
        let mut nodes: Vec<LayoutNode> = Vec::with_capacity(self.metro_nodes.len());
        if !self.canvas_serpentine {
            let mut col_of = vec![0usize; self.metro_nodes.len()];
            for i in 0..self.metro_nodes.len() {
                if let Some(max_p) = parents[i].iter().map(|&p| col_of[p]).max() {
                    col_of[i] = max_p + 1;
                }
            }
            let mut col_counts: HashMap<usize, usize> = HashMap::new();
            let wave_offsets = [34.0_f32, 6.0, 48.0, 12.0, 40.0, 8.0, 34.0];
            for (i, &h) in est_heights.iter().enumerate() {
                let col = col_of[i];
                let row = *col_counts.get(&col).unwrap_or(&0);
                col_counts.insert(col, row + 1);
                let base_x = 28.0 + (col as f32) * COL_STEP_X;
                let base_y = if row == 0 {
                    12.0 + wave_offsets[col % wave_offsets.len()]
                } else {
                    12.0 + (row as f32) * ROW_STEP_Y
                };
                let (ox, oy) = self.node_drag_offsets.get(&i).copied().unwrap_or((0.0, 0.0));
                nodes.push(LayoutNode {
                    idx: i,
                    x: base_x + ox,
                    y: base_y + oy,
                    est_h: h,
                });
            }
        } else {
            let vw = self.canvas_viewport_size.0;
            let cols = if self.metro_nodes.len() >= 5 && (vw <= 0.0 || vw >= 880.0) {
                4usize
            } else {
                3usize
            };
            let mut row_top = 14.0_f32;
            let total = est_heights.len();
            let mut row_idx = 0usize;
            while row_idx * cols < total {
                let start = row_idx * cols;
                let end = (start + cols).min(total);
                let mut max_col_h = 200.0_f32;
                for i in start..end {
                    let col = i - start;
                    let base_x = 24.0 + (col as f32) * COL_STEP_X;
                    let h = est_heights[i];
                    let v_cnt = all_vaults
                        .iter()
                        .filter(|v| v["attached_to_step"].as_str() == Some(self.metro_nodes[i].id.as_str()))
                        .count();
                    let total_h = h + (v_cnt as f32) * (VAULT_GAP + VAULT_H);
                    if total_h > max_col_h {
                        max_col_h = total_h;
                    }
                    let (ox, oy) = self.node_drag_offsets.get(&i).copied().unwrap_or((0.0, 0.0));
                    nodes.push(LayoutNode {
                        idx: i,
                        x: base_x + ox,
                        y: row_top + oy,
                        est_h: h,
                    });
                }
                row_top += max_col_h + 74.0;
                row_idx += 1;
            }
            for e in &mut edges {
                if let (Some(fn_), Some(tn_)) = (nodes.get(e.from_idx), nodes.get(e.to_idx)) {
                    if tn_.y > fn_.y + 80.0 && tn_.x <= fn_.x {
                        e.is_wrap = true;
                        e.is_skip = false;
                    }
                }
            }
        }

        // 4. 收集下挂外挂仓（精准保留 datastore / media_vault / workbench / docs_vault 类型）
        let mut vaults: Vec<VaultGeom> = Vec::new();
        for n in &nodes {
            let sid = self.metro_nodes[n.idx].id.as_str();
            for v in &all_vaults {
                let matches = v["attached_to_step"].as_str() == Some(sid)
                    || v["step_id"].as_str() == Some(sid)
                    || v["step_ids"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(sid)));
                if matches {
                    let kind = v["kind"].as_str().unwrap_or("docs_vault").to_owned();
                    vaults.push(VaultGeom {
                        step_idx: n.idx,
                        kind,
                        vault: v.clone(),
                    });
                }
            }
        }

        (nodes, edges, vaults)
    }

    /// 1:1 还原 GitHub `.canvas-area`：GPU 矢量 DAG + 节点拖拽 + 严格无变形线性缩放 + 独立零遮挡底栏。
    pub fn render_workflow_map_canvas(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let s = self.canvas_scale;
        let tx = self.canvas_tx;
        let ty = self.canvas_ty;
        let card_w = NODE_W * s; // 与连线起点严格等宽
        // 严格线性等比缩放：字号、行高、内边距、圆角、徽章全部随 s 等比伸缩，杜绝卡片变形与折行抖动
        let font_title_px = 13.2 * s;
        let lh_title_px = 18.0 * s;
        let font_body_px = 11.2 * s;
        let lh_body_px = 15.8 * s;
        let font_sm_px = 10.6 * s;
        let lh_sm_px = 14.5 * s;
        let font_tiny_px = 10.0 * s;
        let lh_tiny_px = 13.5 * s;
        let pad_x = 12.0 * s;
        let pad_y = 9.0 * s;

        let input_meta = self.xray_json.as_ref().and_then(|x| x["input_meta"].as_object());
        let card_inputs_arr = self
            .current_catalog_card()
            .and_then(|c| c["inputs"].as_array());
        let steps_xray = self
            .xray_json
            .as_ref()
            .and_then(|x| x.get("steps").filter(|v| v.is_object()).or_else(|| x["slots"].get("steps")));
        let active_preset = self.current_preset_value().cloned();
        let preset_stop_after = active_preset
            .as_ref()
            .and_then(|pr| pr["stop_after"].as_str())
            .unwrap_or("")
            .to_owned();

        let (nodes, edges, vaults) = self.compute_dag_geometry();

        let mut paint_edges: Vec<PaintEdge> = Vec::new();
        let mut gate_pills: Vec<(usize, String, f32, f32, bool)> = Vec::new();
        let mut rendered_gate_from: HashSet<usize> = HashSet::new();
        let mut skip_slot = 0usize;

        for e in &edges {
            let (Some(fn_), Some(tn_)) = (nodes.get(e.from_idx), nodes.get(e.to_idx)) else {
                continue;
            };
            let sx = tx + fn_.x * s + card_w;
            let sy = ty + (fn_.y + PORT_Y) * s;
            let ex = tx + tn_.x * s;
            let ey = ty + (tn_.y + PORT_Y) * s;
            let has_gate = self.pause_steps.contains(&e.from_id);
            let active = e.from_idx == self.selected_step_idx || e.to_idx == self.selected_step_idx;
            let cur_skip = if e.is_skip {
                let k = skip_slot;
                skip_slot += 1;
                k
            } else {
                0
            };

            paint_edges.push(PaintEdge {
                sx,
                sy,
                tx: ex,
                ty: ey,
                is_skip: e.is_skip,
                is_wrap: e.is_wrap,
                is_bypass: e.is_bypass,
                skip_slot: cur_skip,
                active,
                has_gate,
            });

            if !e.is_skip && !e.is_wrap && (ex - sx) > 58.0 && rendered_gate_from.insert(e.from_idx) {
                let mx = (sx + ex) * 0.5;
                let my = (sy + ey) * 0.5;
                gate_pills.push((e.from_idx, e.from_id.clone(), mx, my, has_gate));
            }
        }

        // 深色/浅色全主题自适应色阶（绝不硬编码亮色 hex）
        let col_dot: Hsla = c(p.canvas_dot);
        let col_edge: Hsla = c(p.border_strong);
        let col_edge_active: Hsla = c(p.accent);
        let col_edge_gate: Hsla = c(p.warn_border);
        let col_edge_bypass: Hsla = c(p.ink_muted);
        let dot_step = (20.0 * s).clamp(12.0, 28.0);
        let grid_tx = tx;
        let grid_ty = ty;
        let scale_for_paint = s;

        let vector_layer = canvas(
            |_bounds, _window, _cx| (),
            move |bounds: Bounds<Pixels>, (), window, _cx| {
                let ox = f32::from(bounds.origin.x);
                let oy = f32::from(bounds.origin.y);
                let bw = f32::from(bounds.size.width);
                let bh = f32::from(bounds.size.height);

                let start_x = ((grid_tx % dot_step) + dot_step) % dot_step;
                let start_y = ((grid_ty % dot_step) + dot_step) % dot_step;
                let mut gy = start_y;
                while gy < bh {
                    let mut gx = start_x;
                    while gx < bw {
                        window.paint_quad(fill(
                            Bounds::new(point(px(ox + gx), px(oy + gy)), Size::new(px(1.5), px(1.5))),
                            col_dot,
                        ));
                        gx += dot_step;
                    }
                    gy += dot_step;
                }

                for e in &paint_edges {
                    let sx = ox + e.sx;
                    let sy = oy + e.sy;
                    let ex = ox + e.tx;
                    let ey = oy + e.ty;
                    let stroke_col = if e.is_bypass {
                        col_edge_bypass
                    } else if e.has_gate {
                        col_edge_gate
                    } else if e.active {
                        col_edge_active
                    } else {
                        col_edge
                    };
                    let base_width = if e.active || e.has_gate { 2.2 } else if e.is_skip { 1.35 } else { 1.75 };
                    let width = (base_width * scale_for_paint).clamp(1.0, 3.2);

                    let mut pb = PathBuilder::stroke(px(width));
                    pb.move_to(point(px(sx), px(sy)));
                    if e.is_wrap {
                        let out_x = sx + 40.0 * scale_for_paint;
                        let in_x = ex - 40.0 * scale_for_paint;
                        let mid_y = (sy + ey) * 0.5;
                        pb.line_to(point(px(out_x), px(sy)));
                        pb.line_to(point(px(out_x), px(mid_y)));
                        pb.line_to(point(px(in_x), px(mid_y)));
                        pb.line_to(point(px(in_x), px(ey)));
                        pb.line_to(point(px(ex), px(ey)));
                    } else if e.is_skip {
                        let lift = (62.0 + (e.skip_slot as f32) * 26.0) * scale_for_paint;
                        let top_y = sy.min(ey) - lift;
                        let dx = (ex - sx).abs();
                        let c1x = sx + (dx * 0.25).max(52.0 * scale_for_paint);
                        let c2x = ex - (dx * 0.25).max(52.0 * scale_for_paint);
                        pb.cubic_bezier_to(
                            point(px(ex), px(ey)),
                            point(px(c1x), px(top_y)),
                            point(px(c2x), px(top_y)),
                        );
                    } else {
                        let bend = ((ex - sx).abs() * 0.42).clamp(36.0 * scale_for_paint, 120.0 * scale_for_paint);
                        pb.cubic_bezier_to(
                            point(px(ex), px(ey)),
                            point(px(sx + bend), px(sy)),
                            point(px(ex - bend), px(ey)),
                        );
                    }
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, stroke_col);
                    }

                    let mut arrow = PathBuilder::fill();
                    let tip_x = ex - 1.0 * scale_for_paint;
                    let aw = 8.0 * scale_for_paint;
                    let ah = 4.2 * scale_for_paint;
                    let a_in = 6.0 * scale_for_paint;
                    arrow.move_to(point(px(tip_x), px(ey)));
                    arrow.line_to(point(px(tip_x - aw), px(ey - ah)));
                    arrow.line_to(point(px(tip_x - a_in), px(ey)));
                    arrow.line_to(point(px(tip_x - aw), px(ey + ah)));
                    arrow.close();
                    if let Ok(ap) = arrow.build() {
                        window.paint_path(ap, stroke_col);
                    }
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();

        let mut world = div()
            .id("author-dag-world")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(c(p.page))
            // 实时测量画布真实视口尺寸，首帧/展开收起 AI 抽屉后自动按一屏全览适配蛇形/横排
            .child(
                canvas(
                    {
                        let entity = cx.entity().downgrade();
                        move |bounds: Bounds<Pixels>, _window, cx| {
                            let ox = f32::from(bounds.origin.x);
                            let oy = f32::from(bounds.origin.y);
                            let w = f32::from(bounds.size.width);
                            let h = f32::from(bounds.size.height);
                            let _ = entity.update(cx, |this, cx| {
                                this.canvas_viewport_origin = (ox, oy);
                                let changed = (this.canvas_viewport_size.0 - w).abs() > 24.0
                                    || (this.canvas_viewport_size.1 - h).abs() > 24.0;
                                this.canvas_viewport_size = (w, h);
                                let fit_key = format!(
                                    "{}:{}:{}",
                                    this.selected_card_id,
                                    this.metro_nodes.len(),
                                    this.prefs.author_agent_open
                                );
                                if !this.canvas_layout_manual
                                    && w > 200.0
                                    && h > 140.0
                                    && (this.canvas_auto_fitted_key != fit_key || changed)
                                {
                                    this.canvas_auto_fitted_key = fit_key;
                                    this.fit_canvas_to_content();
                                    cx.notify();
                                }
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    this.canvas_panning = true;
                    this.dragging_node = None;
                    this.canvas_drag_start_mouse = (f32::from(ev.position.x), f32::from(ev.position.y));
                    this.canvas_drag_start_offset = (this.canvas_tx, this.canvas_ty);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                let mx = f32::from(ev.position.x);
                let my = f32::from(ev.position.y);
                if !ev.dragging() {
                    if this.canvas_panning || this.dragging_node.is_some() {
                        this.canvas_panning = false;
                        this.dragging_node = None;
                        cx.notify();
                    }
                    return;
                }
                if let Some((nidx, start_mx, start_my, orig_ox, orig_oy)) = this.dragging_node {
                    let s = this.canvas_scale.max(0.4);
                    let nx = orig_ox + (mx - start_mx) / s;
                    let ny = orig_oy + (my - start_my) / s;
                    this.node_drag_offsets.insert(nidx, (nx, ny));
                    cx.notify();
                } else if this.canvas_panning {
                    let dx = mx - this.canvas_drag_start_mouse.0;
                    let dy = my - this.canvas_drag_start_mouse.1;
                    this.canvas_tx = this.canvas_drag_start_offset.0 + dx;
                    this.canvas_ty = this.canvas_drag_start_offset.1 + dy;
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev: &MouseUpEvent, _, cx| {
                    if this.canvas_panning || this.dragging_node.is_some() {
                        this.canvas_panning = false;
                        this.dragging_node = None;
                        cx.notify();
                    }
                }),
            )
            // 大众直觉滚轮交互：普通滚轮直接以鼠标光标为中心严格等比缩放；Shift+滚轮横向平移；左键拖空白自由平移
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                let (dx, dy) = match ev.delta {
                    ScrollDelta::Pixels(pt) => (f32::from(pt.x), f32::from(pt.y)),
                    ScrollDelta::Lines(pt) => (pt.x * 36.0, pt.y * 36.0),
                };
                if ev.modifiers.shift {
                    let delta = if dx.abs() > 0.5 { dx } else { dy };
                    this.canvas_tx += delta * 1.4;
                } else {
                    let delta = if dy.abs() > 0.01 { dy } else { dx };
                    if delta.abs() > 0.01 {
                        let factor = if delta > 0.0 { 1.08 } else { 1.0 / 1.08 };
                        let mx = f32::from(ev.position.x) - this.canvas_viewport_origin.0;
                        let my = f32::from(ev.position.y) - this.canvas_viewport_origin.1;
                        this.zoom_canvas_at(this.canvas_scale * factor, mx, my);
                    }
                }
                cx.notify();
            }))
            .child(vector_layer);

        // 渲染每个绝对定位的 `.work-card` + 垂挂外挂仓
        for ln in &nodes {
            let idx = ln.idx;
            let node = self.metro_nodes[idx].clone();
            let sel = idx == self.selected_step_idx;
            let highlighted_by_slot = self
                .highlighted_slot_key
                .as_ref()
                .is_some_and(|k| node.bound_input_keys.contains(k));
            let meta = steps_xray.and_then(|m| m.get(&node.id));
            let summary = meta.and_then(|m| m["summary"].as_str()).unwrap_or("").to_owned();
            let guidance = meta.and_then(|m| m["vibe_guidance"].as_str()).unwrap_or("").to_owned();
            let is_human_relay = meta.and_then(|m| m["human_relay"].as_bool()).unwrap_or(false)
                || meta.and_then(|m| m["kind"].as_str()) == Some("human_relay");

            let step_preset_cfg = active_preset
                .as_ref()
                .and_then(|pr| pr["steps"].get(&node.id));
            let is_bypassed = step_preset_cfg
                .and_then(|sc| sc["enabled"].as_bool())
                == Some(false);
            let is_stop_after = preset_stop_after == node.id;
            let mode_lbl = step_preset_cfg
                .and_then(|sc| sc["mode"].as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let step_guidance_override = step_preset_cfg
                .and_then(|sc| sc["guidance"].as_str())
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned);

            let (freedom_lbl, f_fg, f_bg, f_bd, card_bd, note_bar) = match node.freedom.as_str() {
                "slot" => ("有界插槽", p.accent, p.accent_soft, p.accent_border, p.accent_border, p.accent_border),
                "vibe" => ("精炼策略", p.warn, p.warn_soft, p.warn_border, p.warn_border, p.warn_border),
                _ => ("确定性锁死", p.ok, p.ok_soft, p.ok_border, p.ok_border, p.ok_border),
            };

            let step_trial = self
                .recent_trials
                .iter()
                .find(|t| t["step_id"].as_str() == Some(node.id.as_str()));
            let img_cnt = step_trial.and_then(|t| t["image_count"].as_u64()).unwrap_or(0);
            let dur_txt = node.last_duration_ms.map(format_duration_ms).unwrap_or_default();
            let foot_left = if !dur_txt.is_empty() {
                if img_cnt > 0 {
                    format!("{img_cnt} 张预览图 · {dur_txt}")
                } else {
                    format!("已试跑 · {dur_txt}")
                }
            } else {
                "点底部试跑真数据".to_owned()
            };

            let step_id_click = node.id.clone();
            let step_lbl_click = node.label.clone();

            let mut wc_main = div()
                .px(px(pad_x))
                .pt(px(pad_y + 1.0 * s))
                .pb(px(pad_y))
                .v_flex()
                .gap(px(6.0 * s))
                .child(
                    div()
                        .h_flex()
                        .items_start()
                        .justify_between()
                        .gap(px(6.0 * s))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .h_flex()
                                .items_center()
                                .gap(px(6.0 * s))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .px(px(5.0 * s))
                                        .py(px(1.2 * s))
                                        .rounded(px(5.0 * s))
                                        .bg(c(if sel { p.accent_soft } else { p.surface_soft }))
                                        .border_1()
                                        .border_color(c(if sel { p.accent_border } else { p.border }))
                                        .text_size(px(font_tiny_px))
                                        .line_height(px(lh_tiny_px))
                                        .font_semibold()
                                        .text_color(c(if sel { p.accent } else { p.ink_muted }))
                                        .child(format!("{:02}", idx + 1)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .font_bold()
                                        .text_size(px(font_title_px))
                                        .line_height(px(lh_title_px))
                                        .text_color(c(p.ink))
                                        .child(node.label.clone()),
                                ),
                        )
                        .child(scaled_badge(freedom_lbl, f_fg, f_bg, f_bd, s)),
                );

            // 预设策略状态徽标行（本预设终点 / 旁路跳过 / 模式 / 人工接力）
            if is_stop_after || is_bypassed || mode_lbl.is_some() || is_human_relay || step_guidance_override.is_some() {
                wc_main = wc_main.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(4.0 * s))
                        .when(is_stop_after, |d| {
                            d.child(scaled_icon_badge("flag", "本预设终点", p.accent, p.accent_soft, p.accent_border, s))
                        })
                        .when(is_bypassed, |d| {
                            d.child(scaled_icon_badge("skip-forward", "旁路跳过", p.ink_muted, p.recess, p.border, s))
                        })
                        .when(is_human_relay, |d| {
                            d.child(scaled_icon_badge("hand", "人工接力", p.warn, p.warn_soft, p.warn_border, s))
                        })
                        .when_some(mode_lbl, |d, ml| {
                            d.child(scaled_icon_badge("sliders-horizontal", ml, p.info, p.info_soft, p.border, s))
                        })
                        .when(step_guidance_override.is_some(), |d| {
                            d.child(scaled_icon_badge("message-square", "专属微调指引", p.warn, p.warn_soft, p.warn_border, s))
                        }),
                );
            }

            // 统一规范卡片内容（全程严格等比缩放，不随缩放切换或变形）
            if !summary.is_empty() {
                wc_main = wc_main.child(
                    div()
                        .text_size(px(font_body_px))
                        .line_height(px(lh_body_px))
                        .text_color(c(p.ink_secondary))
                        .child(summary),
                );
            }
            if !guidance.is_empty() {
                wc_main = wc_main.child(
                    div()
                        .px(px(7.0 * s))
                        .py(px(4.0 * s))
                        .rounded_r(px(6.0 * s))
                        .bg(c(p.surface_soft))
                        .border_l_2()
                        .border_color(c(note_bar))
                        .text_size(px(font_sm_px))
                        .line_height(px(lh_sm_px))
                        .text_color(c(p.ink_secondary))
                        .child(guidance),
                );
            }
            if !node.bound_input_keys.is_empty() {
                let mut opts = div()
                    .pt(px(5.0 * s))
                    .border_t_1()
                    .border_color(c(p.border))
                    .v_flex()
                    .gap(px(4.0 * s));
                for key in &node.bound_input_keys {
                    let raw = self.effective_inputs.get(key).and_then(Value::as_str).unwrap_or("");
                    let human_lbl = input_meta
                        .and_then(|m| m.get(key))
                        .and_then(|im| im["label"].as_str())
                        .map(|s| s.split('（').next().unwrap_or(s).trim().to_owned())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| key.clone());
                    let choice_lbl = input_meta
                        .and_then(|m| m.get(key))
                        .and_then(|im| im["choice_labels"][raw].as_str())
                        .map(|s| s.split('（').next().unwrap_or(s).trim().to_owned());
                    let choices_cnt = card_inputs_arr
                        .and_then(|arr| arr.iter().find(|i| i["key"].as_str() == Some(key.as_str())))
                        .and_then(|i| i["choices"].as_array())
                        .map(|a| a.len())
                        .unwrap_or(0);
                    let (chips, more) = compact_keyword_chips(raw, 4);
                    let val_preview = if chips.len() > 1 || more > 0 {
                        let mut st = chips.join(",");
                        if more > 0 {
                            st.push_str(&format!(" +{more}"));
                        }
                        st
                    } else {
                        choice_lbl.unwrap_or_else(|| raw.to_owned())
                    };
                    let swap_hint = if choices_cnt > 1 {
                        format!("可换 {choices_cnt} 项 ▾")
                    } else if key.contains("keyword") || raw.contains(',') || raw.contains('，') {
                        "词库可增删".into()
                    } else {
                        "可改".into()
                    };
                    let is_hl = self.highlighted_slot_key.as_deref() == Some(key.as_str());
                    let key_hl = key.clone();
                    let hl_lbl = human_lbl.clone();
                    let sid_slot = node.id.clone();
                    opts = opts.child(
                        div()
                            .id(SharedString::from(format!("dag-opt-{idx}-{key}")))
                            .cursor_pointer()
                            .px(px(7.0 * s))
                            .py(px(3.2 * s))
                            .rounded(px(6.0 * s))
                            .bg(c(if is_hl { p.accent_soft } else { p.surface_soft }))
                            .border_1()
                            .border_color(c(if is_hl { p.accent } else { p.border }))
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0 * s))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.picker_mode {
                                    this.pick_target_for_ai(
                                        format!("插槽 · {hl_lbl} ({key_hl})"),
                                        json!({"kind": "slot", "step_id": sid_slot, "input_key": key_hl}),
                                        cx,
                                    );
                                    return;
                                }
                                this.selected_step_idx = idx;
                                this.highlighted_slot_key = Some(key_hl.clone());
                                this.dock_tab = AuthorDockTab::Slots;
                                this.slots_only_selected_step = true;
                                this.prefs.author_logs_collapsed = false;
                                this.load_selected_step_trial(cx);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(font_sm_px))
                                    .line_height(px(lh_sm_px))
                                    .text_color(c(p.ink_secondary))
                                    .child(format!("{human_lbl}: {val_preview}")),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(font_tiny_px))
                                    .line_height(px(lh_tiny_px))
                                    .font_semibold()
                                    .text_color(c(p.accent))
                                    .child(swap_hint),
                            ),
                    );
                }
                wc_main = wc_main.child(opts);
            }

            let wc_foot = div()
                .px(px(pad_x))
                .py(px(6.0 * s))
                .bg(c(p.surface_soft))
                .border_t_1()
                .border_color(c(p.border))
                .rounded_b(px(11.0 * s))
                .h_flex()
                .items_center()
                .justify_between()
                .gap(px(5.0 * s))
                .child(
                    div()
                        .id(SharedString::from(format!("dag-foot-stat-{idx}")))
                        .cursor_pointer()
                        .min_w_0()
                        .overflow_hidden()
                        .h_flex()
                        .items_center()
                        .gap(px(3.5 * s))
                        .text_size(px(font_sm_px))
                        .line_height(px(lh_sm_px))
                        .font_semibold()
                        .text_color(c(if !dur_txt.is_empty() { p.ok } else { p.ink_muted }))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_step_idx = idx;
                            this.dock_tab = AuthorDockTab::Trial;
                            this.prefs.author_logs_collapsed = false;
                            this.load_selected_step_trial(cx);
                            cx.notify();
                        }))
                        .when(!dur_txt.is_empty(), |d| {
                            d.child(lucide_icon("circle-check", 10.5 * s, p.ok))
                        })
                        .child(foot_left),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .h_flex()
                        .items_center()
                        .gap(px(4.0 * s))
                        .child(
                            div()
                                .id(SharedString::from(format!("dag-inspect-{idx}")))
                                .cursor_pointer()
                                .px(px(5.0 * s))
                                .py(px(3.0 * s))
                                .rounded(px(5.0 * s))
                                .bg(c(p.surface))
                                .border_1()
                                .border_color(c(p.border))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected_step_idx = idx;
                                    this.active_modal = AuthorModal::StepInspector { step_idx: idx };
                                    cx.notify();
                                }))
                                .child(lucide_icon("settings", 11.0 * s, p.ink_secondary)),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("dag-code-{idx}")))
                                .cursor_pointer()
                                .px(px(5.0 * s))
                                .py(px(3.0 * s))
                                .rounded(px(5.0 * s))
                                .bg(c(p.surface))
                                .border_1()
                                .border_color(c(p.border))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected_step_idx = idx;
                                    this.open_selected_step_code(cx);
                                }))
                                .child(lucide_icon("code", 11.0 * s, p.ink_secondary)),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("dag-run-{idx}")))
                                .cursor_pointer()
                                .px(px(7.0 * s))
                                .py(px(2.2 * s))
                                .rounded(px(6.0 * s))
                                .bg(c(p.surface))
                                .border_1()
                                .border_color(c(p.border_strong))
                                .h_flex()
                                .items_center()
                                .gap(px(3.5 * s))
                                .text_size(px(font_tiny_px))
                                .line_height(px(lh_tiny_px))
                                .font_semibold()
                                .text_color(c(p.ink))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.selected_step_idx = idx;
                                    this.dock_tab = AuthorDockTab::Trial;
                                    this.prefs.author_logs_collapsed = false;
                                    this.run_step_trial(false, cx);
                                }))
                                .child(lucide_icon("play", 9.5 * s, p.ink))
                                .child("试跑"),
                        ),
                );

            let card_left = tx + ln.x * s;
            let card_top = ty + ln.y * s;
            let port_d = (9.0 * s).max(4.5);
            let port_top = (PORT_Y * s) - port_d * 0.5;
            let port_bg = if sel { p.accent } else { p.surface };
            let port_bd = if sel { p.accent } else { p.border_strong };
            let cur_off = self.node_drag_offsets.get(&idx).copied().unwrap_or((0.0, 0.0));

            let card_el = div()
                .id(SharedString::from(format!("dag-node-{idx}")))
                .relative()
                .w_full()
                .cursor_pointer()
                .rounded(px(12.0 * s))
                .bg(c(if is_bypassed { p.rail } else { p.surface }))
                .border_1()
                .border_color(c(if sel || highlighted_by_slot { p.accent } else { card_bd }))
                .when(sel, |d| d.border_2().border_color(c(p.accent)))
                .when(is_bypassed, |d| d.opacity(0.62))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.dragging_node = Some((
                            idx,
                            f32::from(ev.position.x),
                            f32::from(ev.position.y),
                            cur_off.0,
                            cur_off.1,
                        ));
                    }),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.picker_mode {
                        this.pick_target_for_ai(
                            format!("步骤 {:02} · {step_lbl_click}", idx + 1),
                            json!({"kind": "step", "step_id": step_id_click}),
                            cx,
                        );
                    } else {
                        this.selected_step_idx = idx;
                        this.load_selected_step_trial(cx);
                        cx.notify();
                    }
                }))
                .v_flex()
                .child(wc_main)
                .child(wc_foot)
                .when(idx > 0, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left(px(-port_d * 0.5))
                            .top(px(port_top))
                            .w(px(port_d))
                            .h(px(port_d))
                            .rounded_full()
                            .bg(c(port_bg))
                            .border_1()
                            .border_color(c(port_bd)),
                    )
                })
                .when(idx + 1 < nodes.len(), |d| {
                    d.child(
                        div()
                            .absolute()
                            .right(px(-port_d * 0.5))
                            .top(px(port_top))
                            .w(px(port_d))
                            .h(px(port_d))
                            .rounded_full()
                            .bg(c(port_bg))
                            .border_1()
                            .border_color(c(port_bd)),
                    )
                });

            let mut node_stack = div()
                .absolute()
                .left(px(card_left))
                .top(px(card_top))
                .w(px(card_w))
                .v_flex()
                .child(card_el);

            for (vi, vg) in vaults.iter().filter(|vg| vg.step_idx == idx).enumerate() {
                let v = &vg.vault;
                let vid = v["id"].as_str().unwrap_or("").to_owned();
                let vtitle = v["title"].as_str().unwrap_or(&vid).to_owned();
                let vdesc = v["description"].as_str().unwrap_or("外挂资产仓 · 点击直读").to_owned();
                let vkind = vg.kind.clone();
                let (v_icon, v_fg, v_bg, v_bd, v_tag, v_left, v_cta) = match vkind.as_str() {
                    "datastore" => ("database", p.ok, p.ok_soft, p.ok_border, "数据仓 · SQLite", "实时 SQLite 沉淀", "打开查库"),
                    "media" | "media_vault" => ("images", p.warn, p.warn_soft, p.warn_border, "媒体资产仓", "锁脸角色/场景素材复用", "打开媒体仓"),
                    "workbench" => ("sliders-horizontal", p.info, p.info_soft, p.border_strong, "交互工作台", "内置参数实验台", "打开工作台"),
                    _ => ("folder-open", p.accent, p.docs_vault_bg, p.accent_border, "文档仓 · 自动预览", "自动扫描清单 + Markdown 预览", "阅读仓内文档"),
                };
                let vid_c = vid.clone();
                let vtitle_c = vtitle.clone();
                let vkind_c = vkind.clone();
                let dash_col = v_fg;

                node_stack = node_stack
                    .child(
                        div()
                            .w_full()
                            .h(px(VAULT_GAP * s))
                            .v_flex()
                            .items_center()
                            .justify_center()
                            .gap(px((2.5 * s).max(1.0)))
                            .child(div().w(px((2.0 * s).max(1.0))).h(px((3.5 * s).max(1.5))).bg(c(dash_col)))
                            .child(div().w(px((2.0 * s).max(1.0))).h(px((3.5 * s).max(1.5))).bg(c(dash_col)))
                            .child(div().w(px((2.0 * s).max(1.0))).h(px((3.5 * s).max(1.5))).bg(c(dash_col))),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("dag-vault-{idx}-{vi}")))
                            .w_full()
                            .cursor_pointer()
                            .px(px(pad_x))
                            .py(px(pad_y))
                            .rounded(px(9.0 * s))
                            .bg(c(v_bg))
                            .border_1()
                            .border_color(c(v_bd))
                            .v_flex()
                            .gap(px(3.0 * s))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.picker_mode {
                                    this.pick_target_for_ai(
                                        format!("外挂仓 · {vtitle_c}"),
                                        json!({"kind": "vault", "vault_id": vid_c, "vault_kind": vkind_c}),
                                        cx,
                                    );
                                    return;
                                }
                                this.open_vault_modal(vid_c.clone(), vtitle_c.clone(), &vkind_c, cx);
                            }))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(5.0 * s))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .h_flex()
                                            .items_center()
                                            .gap(px(4.5 * s))
                                            .child(lucide_icon(v_icon, 11.5 * s, v_fg))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .font_bold()
                                                    .text_size(px(font_body_px))
                                                    .line_height(px(lh_body_px))
                                                    .text_color(c(p.ink))
                                                    .child(vtitle),
                                            ),
                                    )
                                    .child(scaled_badge(v_tag, v_fg, p.surface, v_bd, s)),
                            )
                            .child(
                                div()
                                    .text_size(px(font_sm_px))
                                    .line_height(px(lh_sm_px))
                                    .text_color(c(p.ink_muted))
                                    .child(vdesc),
                            )
                            .child(
                                div()
                                    .pt(px(2.0 * s))
                                    .h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.0 * s))
                                    .text_size(px(font_tiny_px))
                                    .line_height(px(lh_tiny_px))
                                    .font_semibold()
                                    .text_color(c(v_fg))
                                    .child(v_left)
                                    .child(
                                        div()
                                            .h_flex()
                                            .items_center()
                                            .gap(px(2.5 * s))
                                            .child(v_cta)
                                            .child(lucide_icon("arrow-up-right", 10.0 * s, v_fg)),
                                    ),
                            ),
                    );
            }

            world = world.child(node_stack);
        }

        // 渲染挂在每条主连线中点的可点击停顿口药丸（严格随 s 等比缩放）
        for (gi, (from_idx, from_id, mx, my, has_gate)) in gate_pills.into_iter().enumerate() {
            let fid_p = from_id.clone();
            world = world.child(
                div()
                    .id(SharedString::from(format!("dag-gate-{gi}-{from_idx}")))
                    .absolute()
                    .left(px(mx - 28.0 * s))
                    .top(px(my - 11.5 * s))
                    .cursor_pointer()
                    .px(px(7.5 * s))
                    .py(px(2.5 * s))
                    .rounded(px(99.0 * s))
                    .bg(c(if has_gate { p.warn_soft } else { p.surface }))
                    .border_1()
                    .border_color(c(if has_gate { p.warn_border } else { p.border_strong }))
                    .h_flex()
                    .items_center()
                    .gap(px(3.5 * s))
                    .text_size(px(font_tiny_px))
                    .line_height(px(lh_tiny_px))
                    .font_semibold()
                    .text_color(c(if has_gate { p.warn } else { p.ink_muted }))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.picker_mode {
                            this.pick_target_for_ai(
                                format!("停顿口 · {fid_p}"),
                                json!({"kind": "gate", "step_id": fid_p}),
                                cx,
                            );
                            return;
                        }
                        this.toggle_step_pause_gate(from_id.clone(), cx);
                    }))
                    .child(lucide_icon(
                        if has_gate { "hand" } else { "zap" },
                        10.0 * s,
                        if has_gate { p.warn } else { p.ink_muted },
                    ))
                    .child(if has_gate { "停顿口" } else { "直通" }),
            );
        }

        // ===== 顶栏独立步骤快跳条（自动折行、绝不截断或盖住卡片） =====
        let steps_bar = div()
            .px(px(14.))
            .py(px(6.))
            .bg(c(p.surface_soft))
            .border_b_1()
            .border_color(c(p.border))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .children(self.metro_nodes.iter().enumerate().map(|(idx, node)| {
                let sel = idx == self.selected_step_idx;
                let is_last = idx + 1 == self.metro_nodes.len();
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .id(SharedString::from(format!("cstep-jump-{idx}")))
                            .cursor_pointer()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(7.))
                            .bg(c(if sel { p.accent_soft } else { p.surface }))
                            .border_1()
                            .border_color(c(if sel { p.accent_border } else { p.border }))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(if sel { p.accent } else { p.ink_secondary }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_step_idx = idx;
                                this.focus_canvas_on_step(idx);
                                this.load_selected_step_trial(cx);
                                cx.notify();
                            }))
                            .child(format!("{:02} {}", idx + 1, node.label)),
                    )
                    .when(!is_last, |d| d.child(div().text_xs().text_color(c(p.ink_muted)).child("›")))
            }));

        // ===== 独立 34px 零遮挡画布底栏（缩放 + Fit + 布局切换 + 复位拖拽 + 图例，绝不盖住外挂仓与 Toast！） =====
        let zoom_pct = (self.canvas_scale * 100.0).round() as i32;
        let has_drag_offsets = !self.node_drag_offsets.is_empty();
        let canvas_footer = div()
            .h(px(34.))
            .px(px(14.))
            .bg(c(p.surface))
            .border_t_1()
            .border_color(c(p.border))
            .h_flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .px(px(4.))
                            .py(px(1.))
                            .rounded(px(6.))
                            .bg(c(p.rail))
                            .border_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_center()
                            .gap(px(2.))
                            .child(
                                div()
                                    .id("dag-zoom-out")
                                    .cursor_pointer()
                                    .w(px(22.))
                                    .h(px(22.))
                                    .rounded(px(5.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .text_color(c(p.ink_secondary))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let (vw, vh) = this.canvas_viewport_size;
                                        let cx_pt = if vw > 100.0 { vw * 0.5 } else { 480.0 };
                                        let cy_pt = if vh > 100.0 { vh * 0.5 } else { 220.0 };
                                        this.zoom_canvas_at(this.canvas_scale / 1.15, cx_pt, cy_pt);
                                        cx.notify();
                                    }))
                                    .child(lucide_icon("minus", 12.0, p.ink_secondary)),
                            )
                            .child(
                                div()
                                    .id("dag-zoom-100")
                                    .cursor_pointer()
                                    .w(px(40.))
                                    .text_center()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(c(p.ink_muted))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let (vw, vh) = this.canvas_viewport_size;
                                        let cx_pt = if vw > 100.0 { vw * 0.5 } else { 480.0 };
                                        let cy_pt = if vh > 100.0 { vh * 0.5 } else { 220.0 };
                                        this.zoom_canvas_at(1.0, cx_pt, cy_pt);
                                        cx.notify();
                                    }))
                                    .child(format!("{zoom_pct}%")),
                            )
                            .child(
                                div()
                                    .id("dag-zoom-in")
                                    .cursor_pointer()
                                    .w(px(22.))
                                    .h(px(22.))
                                    .rounded(px(5.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let (vw, vh) = this.canvas_viewport_size;
                                        let cx_pt = if vw > 100.0 { vw * 0.5 } else { 480.0 };
                                        let cy_pt = if vh > 100.0 { vh * 0.5 } else { 220.0 };
                                        this.zoom_canvas_at(this.canvas_scale * 1.15, cx_pt, cy_pt);
                                        cx.notify();
                                    }))
                                    .child(lucide_icon("plus", 12.0, p.ink_secondary)),
                            )
                            .child(
                                div()
                                    .id("dag-zoom-fit")
                                    .cursor_pointer()
                                    .px(px(6.))
                                    .h(px(22.))
                                    .rounded(px(5.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .text_color(c(p.ink_secondary))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.canvas_layout_manual = false;
                                        this.fit_canvas_to_content();
                                        cx.notify();
                                    }))
                                    .child(icon_label("maximize-2", 11.5, p.ink_secondary, "适配全图", 4.0)),
                            ),
                    )
                    .child(
                        div()
                            .id("dag-layout-toggle")
                            .cursor_pointer()
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(c(p.rail))
                            .border_1()
                            .border_color(c(p.border))
                            .text_xs()
                            .font_semibold()
                            .text_color(c(p.ink_secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.canvas_layout_manual = true;
                                this.canvas_serpentine = !this.canvas_serpentine;
                                this.node_drag_offsets.clear();
                                this.fit_canvas_to_content();
                                cx.notify();
                            }))
                            .child(icon_label(
                                if self.canvas_serpentine { "workflow" } else { "layout-grid" },
                                12.0,
                                p.ink_secondary,
                                if self.canvas_serpentine { "切回横向 DAG" } else { "切为蛇形地图" },
                                4.5,
                            )),
                    )
                    .when(has_drag_offsets, |d| {
                        d.child(
                            div()
                                .id("dag-reset-pos")
                                .cursor_pointer()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .bg(c(p.rail))
                                .border_1()
                                .border_color(c(p.border))
                                .text_xs()
                                .text_color(c(p.ink_muted))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.node_drag_offsets.clear();
                                    this.fit_canvas_to_content();
                                    cx.notify();
                                }))
                                .child(icon_label("rotate-ccw", 11.5, p.ink_muted, "重排节点", 4.0)),
                        )
                    }),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(10.))
                    .text_xs()
                    .text_color(c(p.ink_muted))
                    .child("滚轮等比缩放 · 拖空白平移 · Shift+滚轮横移")
                    .child(div().h_flex().items_center().gap(px(4.)).child(status_dot(p.warn_border)).child("停顿口")),
            );

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .v_flex()
            .child(steps_bar)
            .child(world)
            .child(canvas_footer)
    }
}
