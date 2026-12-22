//! 作者设计台动态 DAG 链路画布：
//! - 高对比制图板层次（深/浅双主题均清晰区分画布底色、立体投影节点卡、选中聚焦高亮与下挂外挂仓）
//! - 充裕节点尺寸与自由换行摘要（彻底杜绝节点说明与外挂仓标题/描述的半句截断）
//! - 画布节点内真实可用的浮层下拉菜单（点 `▾` 原地展开完整中文选项并即时切换；非枚举项原地展开 AI 优先调整浮卡，零假下拉、零手输参数）

use crate::author_app::AuthorDeskApp;
use crate::author_app::state::{AuthorDockTab, AuthorModal};
use crate::contract::{compact_keyword_chips, parse_keyword_tags};
use crate::human_view::human_scalar_value;
use crate::runtime_app::state::format_duration_ms;
use crate::theme::{MONO_FONT, c};
use crate::ui_kit::btn_mono;
use crate::widgets::lucide_icon;
use gpui_kit::component::StyledExt;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Bounds, Context, Div, Hsla, InteractiveElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    ParentElement, PathBuilder, Pixels, ScrollDelta, ScrollEvent, SharedString, Size,
    StatefulInteractiveElement, Styled, canvas, div, fill, point, px,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

const NODE_W: f32 = 332.0;
const NODE_H: f32 = 236.0;
const GAP_X: f32 = 34.0;
const GAP_Y: f32 = 36.0;
const VAULT_W: f32 = 332.0;
const VAULT_H: f32 = 70.0;
const VAULT_GAP: f32 = 10.0;
const UTURN: f32 = 60.0;

#[derive(Clone)]
struct LayoutNode {
    idx: usize,
    x: f32,
    y: f32,
    row: usize,
}

#[derive(Clone)]
struct DagEdge {
    from_idx: usize,
    to_idx: usize,
    from_id: String,
    is_skip: bool,
    is_bypass: bool,
}

#[derive(Clone)]
struct VaultGeom {
    step_idx: usize,
    vault: Value,
    kind: String,
    stack_rank: usize,
}

#[derive(Clone)]
struct PaintEdge {
    sx: f32,
    sy: f32,
    c1x: f32,
    c1y: f32,
    c2x: f32,
    c2y: f32,
    tx: f32,
    ty: f32,
    is_outgoing: bool,
    is_incoming: bool,
    is_bypass: bool,
    has_gate: bool,
}

#[derive(Clone)]
struct VaultLine {
    x: f32,
    y1: f32,
    y2: f32,
}

fn infer_vault_kind(v: &Value) -> String {
    let raw = v["kind"]
        .as_str()
        .or_else(|| v["vault_kind"].as_str())
        .or_else(|| v["type"].as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(
        raw.as_str(),
        "datastore" | "sqlite" | "db" | "database" | "sqlite_datastore"
    ) {
        return "datastore".into();
    }
    if matches!(raw.as_str(), "media" | "media_vault" | "assets" | "images") {
        return "media".into();
    }
    if matches!(raw.as_str(), "workbench" | "ui_workbench" | "studio") {
        return "workbench".into();
    }
    let id_l = v["id"].as_str().unwrap_or("").to_ascii_lowercase();
    let title_l = v["title"].as_str().unwrap_or("").to_ascii_lowercase();
    let path_l = v["path"]
        .as_str()
        .or_else(|| v["db_path"].as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if path_l.ends_with(".db")
        || path_l.ends_with(".sqlite")
        || id_l.contains("datastore")
        || id_l.contains("arsenal")
        || id_l.ends_with("-db")
        || title_l.contains("数据仓")
        || title_l.contains("军火库")
        || title_l.contains("sqlite")
    {
        "datastore".into()
    } else if id_l.contains("media") || title_l.contains("媒体") || title_l.contains("角色") {
        "media".into()
    } else if id_l.contains("workbench") || title_l.contains("工作台") {
        "workbench".into()
    } else {
        "docs".into()
    }
}

impl AuthorDeskApp {
    /// 将画布平滑居中到目标步骤卡片。
    pub fn focus_canvas_on_step(&mut self, idx: usize) {
        let (nodes, _, _) = self.compute_dag_geometry();
        let Some(ln) = nodes.iter().find(|n| n.idx == idx) else {
            return;
        };
        let (vw, vh) = self.canvas_viewport_size;
        let w = if vw > 200.0 { vw } else { 1040.0 };
        let h = if vh > 140.0 { vh - 32.0 } else { 480.0 };
        let s = self.canvas_scale;
        let left = self.canvas_tx + ln.x * s;
        let top = self.canvas_ty + ln.y * s;
        let m = 32.0;
        let visible = left >= m
            && top >= m
            && left + NODE_W * s <= w - m
            && top + NODE_H * s <= h - m;
        if !visible {
            self.canvas_tx = w * 0.5 - (ln.x + NODE_W * 0.5) * s;
            self.canvas_ty = h * 0.5 - (ln.y + NODE_H * 0.5) * s;
        }
    }

    /// 以画布局部坐标点为锚点等比缩放。
    pub fn zoom_canvas_at(&mut self, new_scale: f32, anchor_local_x: f32, anchor_local_y: f32) {
        let next = new_scale.clamp(0.32, 1.85);
        let ratio = next / self.canvas_scale.max(0.01);
        self.canvas_tx = anchor_local_x - (anchor_local_x - self.canvas_tx) * ratio;
        self.canvas_ty = anchor_local_y - (anchor_local_y - self.canvas_ty) * ratio;
        self.canvas_scale = next;
    }

    /// 精确适配整张拓扑图与下挂外挂仓到当前视口。
    pub fn fit_canvas_to_content(&mut self) {
        let (vw, vh) = self.canvas_viewport_size;
        let w = if vw > 200.0 { vw } else { 1160.0 };
        let h = if vh > 140.0 { vh - 32.0 } else { 480.0 };

        if !self.canvas_layout_manual {
            self.canvas_serpentine = self.metro_nodes.len() >= 5;
        }

        let (nodes, _, vaults) = self.compute_dag_geometry();
        if nodes.is_empty() {
            self.canvas_scale = 1.0;
            self.canvas_tx = 48.0;
            self.canvas_ty = 48.0;
            return;
        }

        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for n in &nodes {
            min_x = min_x.min(n.x);
            min_y = min_y.min(n.y);
            max_x = max_x.max(n.x + NODE_W);
            max_y = max_y.max(n.y + NODE_H);
            let v_cnt = vaults.iter().filter(|vg| vg.step_idx == n.idx).count() as f32;
            if v_cnt > 0.0 {
                let v_bottom = n.y + NODE_H + VAULT_GAP + v_cnt * VAULT_H + (v_cnt - 1.0) * 10.0;
                max_y = max_y.max(v_bottom);
            }
        }
        if self.canvas_serpentine && nodes.len() > 4 {
            max_x += UTURN * 0.72;
        }
        let bw = (max_x - min_x).max(NODE_W);
        let bh = (max_y - min_y).max(NODE_H);
        let pad_x = 24.0;
        let top_reserved = 40.0;
        let bot_pad = 24.0;
        let k = ((w - pad_x * 2.0) / bw)
            .min((h - top_reserved - bot_pad) / bh)
            .clamp(0.78, 1.0);
        self.canvas_scale = k;
        self.canvas_tx = ((w - bw * k) * 0.5).max(pad_x) - min_x * k;
        self.canvas_ty = (top_reserved + ((h - top_reserved - bot_pad) - bh * k) * 0.5)
            .max(top_reserved)
            - min_y * k;
    }

    fn compute_dag_geometry(&self) -> (Vec<LayoutNode>, Vec<DagEdge>, Vec<VaultGeom>) {
        let all_vaults = self
            .xray_json
            .as_ref()
            .and_then(|x| {
                x["attached_vaults"]
                    .as_array()
                    .or_else(|| x["vaults"].as_array())
            })
            .cloned()
            .unwrap_or_default();
        let active_preset = self.current_preset_value();

        let id_to_idx: HashMap<&str, usize> = self
            .metro_nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect();

        let mut vaults: Vec<VaultGeom> = Vec::new();
        let mut step_vault_counts: HashMap<usize, usize> = HashMap::new();
        for v in all_vaults {
            let sid = v["attached_to_step"]
                .as_str()
                .or_else(|| v["step_id"].as_str())
                .unwrap_or("");
            if let Some(&sidx) = id_to_idx.get(sid) {
                let rank = *step_vault_counts.get(&sidx).unwrap_or(&0);
                *step_vault_counts.entry(sidx).or_insert(0) += 1;
                let kind = infer_vault_kind(&v);
                vaults.push(VaultGeom {
                    step_idx: sidx,
                    vault: v,
                    kind,
                    stack_rank: rank,
                });
            }
        }

        let row0_max_vaults = (0..self.metro_nodes.len().min(4))
            .map(|i| *step_vault_counts.get(&i).unwrap_or(&0))
            .max()
            .unwrap_or(0);
        let effective_gap_y = if row0_max_vaults > 0 {
            (VAULT_GAP
                + (row0_max_vaults as f32) * VAULT_H
                + ((row0_max_vaults - 1) as f32) * 8.0
                + 24.0)
                .max(GAP_Y)
        } else {
            GAP_Y
        };

        let mut nodes = Vec::with_capacity(self.metro_nodes.len());
        for i in 0..self.metro_nodes.len() {
            let (base_x, base_y, row) = if !self.canvas_serpentine {
                ((i as f32) * (NODE_W + GAP_X), 0.0, 0)
            } else {
                let row = i / 4;
                let c = i % 4;
                let col = if row % 2 == 0 { c } else { 3 - c };
                (
                    (col as f32) * (NODE_W + GAP_X),
                    (row as f32) * (NODE_H + effective_gap_y),
                    row,
                )
            };
            let (dx, dy) = self.node_drag_offsets.get(&i).copied().unwrap_or((0.0, 0.0));
            nodes.push(LayoutNode {
                idx: i,
                x: base_x + dx,
                y: base_y + dy,
                row,
            });
        }

        let mut edges = Vec::new();
        for i in 0..self.metro_nodes.len().saturating_sub(1) {
            let next_id = &self.metro_nodes[i + 1].id;
            let skipped = active_preset
                .and_then(|pr| pr["steps"][next_id]["enabled"].as_bool())
                == Some(false);
            edges.push(DagEdge {
                from_idx: i,
                to_idx: i + 1,
                from_id: self.metro_nodes[i].id.clone(),
                is_skip: false,
                is_bypass: skipped,
            });
        }

        (nodes, edges, vaults)
    }

    /// 渲染高对比、零截断、支持原地展开真实下拉菜单的动态流程画布。
    pub fn render_workflow_map_canvas(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p();
        let (nodes, edges, vaults) = self.compute_dag_geometry();
        let s = self.canvas_scale;
        let tx = self.canvas_tx;
        let ty = self.canvas_ty;

        let steps_xray = self.xray_json.as_ref().and_then(|x| {
            x.get("steps")
                .filter(|v| v.is_object())
                .or_else(|| x["slots"].get("steps"))
        });
        let input_meta = self
            .xray_json
            .as_ref()
            .and_then(|x| x["input_meta"].as_object());
        let card_inputs_arr = self
            .current_catalog_card()
            .and_then(|c| c["inputs"].as_array())
            .or_else(|| self.card_json["inputs"].as_array());
        let active_preset = self.current_preset_value();

        // 计算每条贝塞尔边及中点停顿口坐标
        let mut paint_edges: Vec<PaintEdge> = Vec::new();
        let mut gate_pills: Vec<(usize, String, f32, f32, bool)> = Vec::new();

        for e in &edges {
            let a = &nodes[e.from_idx];
            let b = &nodes[e.to_idx];
            let mid_y = NODE_H * 0.5;
            let same_row = a.row == b.row;

            let (sx_w, sy_w, ex_w, ey_w, sdx, sdy, tdx, tdy, k) =
                if !self.canvas_serpentine || (same_row && a.row % 2 == 0) {
                    let sx = a.x + NODE_W;
                    let sy = a.y + mid_y;
                    let ex = b.x;
                    let ey = b.y + mid_y;
                    (sx, sy, ex, ey, 1.0, 0.0, -1.0, 0.0, ((ex - sx).abs() * 0.5).max(36.0))
                } else if same_row {
                    let sx = a.x;
                    let sy = a.y + mid_y;
                    let ex = b.x + NODE_W;
                    let ey = b.y + mid_y;
                    (sx, sy, ex, ey, -1.0, 0.0, 1.0, 0.0, ((ex - sx).abs() * 0.5).max(36.0))
                } else if a.row % 2 == 0 {
                    let sx = a.x + NODE_W;
                    let sy = a.y + mid_y;
                    let ex = b.x + NODE_W;
                    let ey = b.y + mid_y;
                    (sx, sy, ex, ey, 1.0, 0.0, 1.0, 0.0, UTURN)
                } else {
                    let sx = a.x;
                    let sy = a.y + mid_y;
                    let ex = b.x;
                    let ey = b.y + mid_y;
                    (sx, sy, ex, ey, -1.0, 0.0, -1.0, 0.0, UTURN)
                };

            let c1x_w = sx_w + sdx * k;
            let c1y_w = sy_w + sdy * k;
            let c2x_w = ex_w + tdx * k;
            let c2y_w = ey_w + tdy * k;

            let mid_x_w = 0.125 * sx_w + 0.375 * c1x_w + 0.375 * c2x_w + 0.125 * ex_w;
            let mid_y_w = 0.125 * sy_w + 0.375 * c1y_w + 0.375 * c2y_w + 0.125 * ey_w;

            let has_gate = self.pause_steps.contains(&e.from_id);
            let is_outgoing = e.from_idx == self.selected_step_idx;
            let is_incoming = e.to_idx == self.selected_step_idx;

            paint_edges.push(PaintEdge {
                sx: tx + sx_w * s,
                sy: ty + sy_w * s,
                c1x: tx + c1x_w * s,
                c1y: ty + c1y_w * s,
                c2x: tx + c2x_w * s,
                c2y: ty + c2y_w * s,
                tx: tx + ex_w * s,
                ty: ty + ey_w * s,
                is_outgoing,
                is_incoming,
                is_bypass: e.is_bypass,
                has_gate,
            });

            if !e.is_skip {
                gate_pills.push((
                    e.from_idx,
                    e.from_id.clone(),
                    tx + mid_x_w * s,
                    ty + mid_y_w * s,
                    has_gate,
                ));
            }
        }

        // 外挂仓垂直虚线连接
        let mut vault_lines: Vec<VaultLine> = Vec::new();
        let mut seen_vault_step = HashSet::new();
        for vg in &vaults {
            if seen_vault_step.insert(vg.step_idx) {
                if let Some(n) = nodes.get(vg.step_idx) {
                    vault_lines.push(VaultLine {
                        x: tx + (n.x + NODE_W * 0.5) * s,
                        y1: ty + (n.y + NODE_H) * s,
                        y2: ty + (n.y + NODE_H + VAULT_GAP) * s,
                    });
                }
            }
        }

        // 矢量层：清晰制图点阵 + 外挂仓虚线 + 贝塞尔连线 + 端口圆点
        let col_dot: Hsla = c(p.canvas_dot);
        let col_edge: Hsla = c(p.edge);
        let col_outgoing: Hsla = c(p.accent);
        let col_incoming: Hsla = c(p.ink);
        let col_bypass: Hsla = c(p.ink_muted);
        let col_canvas_bg: Hsla = c(p.page);
        let dot_step = (22.0 * s).clamp(12.0, 32.0);
        let grid_tx = tx;
        let grid_ty = ty;
        let s_paint = s;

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
                            Bounds::new(
                                point(px(ox + gx), px(oy + gy)),
                                Size::new(px(1.4), px(1.4)),
                            ),
                            col_dot,
                        ));
                        gx += dot_step;
                    }
                    gy += dot_step;
                }

                let dash_h = (4.0 * s_paint).max(2.0);
                let dash_gap = (4.0 * s_paint).max(2.0);
                let line_w = (1.6 * s_paint).max(1.2);
                for vl in &vault_lines {
                    let mut y = vl.y1;
                    while y < vl.y2 {
                        let seg = (vl.y2 - y).min(dash_h);
                        window.paint_quad(fill(
                            Bounds::new(
                                point(px(ox + vl.x - line_w * 0.5), px(oy + y)),
                                Size::new(px(line_w), px(seg)),
                            ),
                            col_edge,
                        ));
                        y += dash_h + dash_gap;
                    }
                }

                for e in &paint_edges {
                    let stroke_col = if e.is_bypass {
                        col_bypass
                    } else if e.is_outgoing {
                        col_outgoing
                    } else if e.is_incoming {
                        col_incoming
                    } else {
                        col_edge
                    };
                    let width = if e.is_outgoing || e.is_incoming || e.has_gate {
                        (2.4 * s_paint).clamp(1.6, 3.0)
                    } else {
                        (1.8 * s_paint).clamp(1.3, 2.4)
                    };
                    let mut pb = PathBuilder::stroke(px(width));
                    pb.move_to(point(px(ox + e.sx), px(oy + e.sy)));
                    pb.cubic_bezier_to(
                        point(px(ox + e.tx), px(oy + e.ty)),
                        point(px(ox + e.c1x), px(oy + e.c1y)),
                        point(px(ox + e.c2x), px(oy + e.c2y)),
                    );
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, stroke_col);
                    }

                    let r = (4.0 * s_paint).clamp(2.5, 5.0);
                    for (px_p, py_p) in [(e.sx, e.sy), (e.tx, e.ty)] {
                        let outer = Bounds::new(
                            point(px(ox + px_p - r), px(oy + py_p - r)),
                            Size::new(px(r * 2.0), px(r * 2.0)),
                        );
                        window.paint_quad(fill(outer, stroke_col));
                        let inner_r = (r - 1.5).max(1.0);
                        let inner = Bounds::new(
                            point(px(ox + px_p - inner_r), px(oy + py_p - inner_r)),
                            Size::new(px(inner_r * 2.0), px(inner_r * 2.0)),
                        );
                        window.paint_quad(fill(inner, col_canvas_bg));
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
                                    "{}:{}:{}:{}",
                                    this.selected_card_id,
                                    this.metro_nodes.len(),
                                    this.prefs.author_agent_open,
                                    this.prefs.author_logs_collapsed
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
            .child(vector_layer)
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                // 下拉菜单展开时不意外缩放画布
                if this.canvas_open_slot_menu.is_some() {
                    return;
                }
                let delta = match ev.delta {
                    ScrollDelta::Pixels(pt) => (f32::from(pt.x), f32::from(pt.y)),
                    ScrollDelta::Lines(pt) => (pt.x * 36.0, pt.y * 36.0),
                };
                if ev.modifiers.shift {
                    this.canvas_tx += if delta.0.abs() > 0.1 { delta.0 } else { delta.1 };
                } else {
                    let factor = if delta.1 > 0.0 { 1.10 } else { 1.0 / 1.10 };
                    let lx = f32::from(ev.position.x) - this.canvas_viewport_origin.0;
                    let ly = f32::from(ev.position.y) - this.canvas_viewport_origin.1;
                    this.zoom_canvas_at(this.canvas_scale * factor, lx, ly);
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    this.canvas_panning = true;
                    this.canvas_drag_start_mouse =
                        (f32::from(ev.position.x), f32::from(ev.position.y));
                    this.canvas_drag_start_offset = (this.canvas_tx, this.canvas_ty);
                    this.highlighted_slot_key = None;
                    this.canvas_open_slot_menu = None;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if let Some((nidx, sx0, sy0, ox0, oy0)) = this.dragging_node {
                    if ev.dragging() {
                        let dx = (f32::from(ev.position.x) - sx0) / this.canvas_scale.max(0.2);
                        let dy = (f32::from(ev.position.y) - sy0) / this.canvas_scale.max(0.2);
                        if dx.abs() > 3.0 || dy.abs() > 3.0 {
                            this.node_drag_offsets.insert(nidx, (ox0 + dx, oy0 + dy));
                            this.canvas_open_slot_menu = None;
                            cx.notify();
                        }
                    }
                    return;
                }
                if this.canvas_panning && ev.dragging() {
                    let dx = f32::from(ev.position.x) - this.canvas_drag_start_mouse.0;
                    let dy = f32::from(ev.position.y) - this.canvas_drag_start_mouse.1;
                    this.canvas_tx = this.canvas_drag_start_offset.0 + dx;
                    this.canvas_ty = this.canvas_drag_start_offset.1 + dy;
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.dragging_node.is_some() || this.canvas_panning {
                        this.dragging_node = None;
                        this.canvas_panning = false;
                        cx.notify();
                    }
                }),
            );

        // ===== 渲染高对比立体步骤节点卡片（408×224，等比清晰缩放 + 完整不截断摘要 + 真实下拉插槽） =====
        let card_w = NODE_W * s;
        let card_h = NODE_H * s;
        let px_card = 14.0 * s;

        for ln in &nodes {
            let idx = ln.idx;
            let node = self.metro_nodes[idx].clone();
            let sel = idx == self.selected_step_idx;
            let meta = steps_xray.and_then(|m| m.get(&node.id));
            let summary = meta
                .and_then(|m| m["summary"].as_str())
                .filter(|x| !x.trim().is_empty())
                .unwrap_or("按流程执行这一步，并把清晰结果交给下一步。")
                .to_owned();
            let is_locked_step = node.freedom == "locked";
            let is_vibe_step = node.freedom == "vibe";
            let is_bypassed = active_preset
                .and_then(|pr| pr["steps"][&node.id]["enabled"].as_bool())
                == Some(false);
            let dur_txt = node.last_duration_ms.map(format_duration_ms).unwrap_or_default();

            let (role_lbl, role_dot_col) = if is_bypassed {
                ("已跳过", p.warn)
            } else if is_locked_step {
                ("锁死底座", p.ink_muted)
            } else if is_vibe_step {
                ("AI 自由改", p.lav)
            } else {
                ("插槽可调", p.accent)
            };

            let step_id_click = node.id.clone();
            let step_lbl_click = node.label.clone();
            let cur_off = self.node_drag_offsets.get(&idx).copied().unwrap_or((0.0, 0.0));

            // 1. 节点顶栏（Linear / Figma 克制质感：微圆点区分角色，绝不用大面积彩色边框污染画布）
            let header_row = div()
                .h(px(42.0 * s))
                .flex_shrink_0()
                .px(px(px_card))
                .h_flex()
                .items_center()
                .gap(px(8.0 * s))
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(MONO_FONT)
                        .text_size(px((12.5 * s).max(10.0)))
                        .font_semibold()
                        .text_color(c(if sel { p.ink } else { p.ink_muted }))
                        .child(format!("{:02}", idx + 1)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px((15.5 * s).max(11.5)))
                        .font_bold()
                        .text_color(c(p.ink))
                        .child(node.label.clone()),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .px(px((8.0 * s).max(5.5)))
                        .py(px((2.5 * s).max(1.5)))
                        .rounded(px((5.0 * s).max(4.0)))
                        .bg(c(p.recess))
                        .border_1()
                        .border_color(c(p.border))
                        .h_flex()
                        .items_center()
                        .gap(px((5.0 * s).max(3.5)))
                        .text_size(px((11.0 * s).max(9.5)))
                        .font_medium()
                        .text_color(c(if is_locked_step { p.ink_muted } else { p.ink_secondary }))
                        .when(is_locked_step, |d| {
                            d.child(lucide_icon("lock", (10.0 * s).max(8.0), p.ink_muted))
                        })
                        .when(!is_locked_step, |d| {
                            d.child(
                                div()
                                    .w(px((5.5 * s).max(4.5)))
                                    .h(px((5.5 * s).max(4.5)))
                                    .rounded_full()
                                    .bg(c(role_dot_col)),
                            )
                        })
                        .child(role_lbl),
                );

            // 2. 节点插槽条（极简无框微凹槽，点击原地展开真实浮层下拉/AI 调整菜单）
            let mut slot_list = div().mt(px(6.0 * s)).v_flex().gap(px(4.5 * s));
            for key in node.bound_input_keys.iter().take(2) {
                let raw = self
                    .effective_inputs
                    .get(key)
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let human_lbl = input_meta
                    .and_then(|m| m.get(key))
                    .and_then(|im| im["label"].as_str())
                    .map(|l| l.split('（').next().unwrap_or(l).trim().to_owned())
                    .filter(|l| !l.is_empty())
                    .unwrap_or_else(|| key.clone());
                let is_enum = card_inputs_arr
                    .and_then(|arr| arr.iter().find(|i| i["key"].as_str() == Some(key.as_str())))
                    .and_then(|i| i["choices"].as_array())
                    .is_some_and(|a| a.len() > 1);
                let (chips, more) = compact_keyword_chips(raw, 2);
                let val_txt = if !is_enum && (chips.len() > 1 || more > 0) {
                    let mut st = chips.join("、");
                    if more > 0 {
                        st.push_str(&format!(" 等{}词", chips.len() + more));
                    }
                    st
                } else {
                    let full = human_scalar_value(key, raw, input_meta);
                    full.split('（').next().unwrap_or(&full).trim().to_owned()
                };

                let is_menu_open = self
                    .canvas_open_slot_menu
                    .as_ref()
                    .is_some_and(|(n_i, k)| *n_i == idx && k == key);
                let hl = is_menu_open || self.highlighted_slot_key.as_deref() == Some(key.as_str());
                let key_c = key.clone();
                let lbl_c = human_lbl.clone();
                let sid_c = node.id.clone();

                slot_list = slot_list.child(
                    div()
                        .id(SharedString::from(format!("dag-opt-{idx}-{key}")))
                        .cursor_pointer()
                        .h(px(30.0 * s))
                        .w_full()
                        .px(px(10.0 * s))
                        .rounded(px(6.0 * s))
                        .bg(c(if hl { p.accent_soft } else { p.slot_bg }))
                        .border_1()
                        .border_color(c(if hl { p.accent_border } else { p.border }))
                        .h_flex()
                        .items_center()
                        .gap(px(5.0 * s))
                        .text_size(px((12.0 * s).max(9.5)))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if this.picker_mode {
                                this.pick_target_for_ai(
                                    format!("设置项 · {lbl_c}"),
                                    json!({"kind": "slot", "step_id": sid_c, "input_key": key_c}),
                                    cx,
                                );
                                return;
                            }
                            this.selected_step_idx = idx;
                            this.highlighted_slot_key = Some(key_c.clone());
                            let already = this
                                .canvas_open_slot_menu
                                .as_ref()
                                .is_some_and(|(ni, k)| *ni == idx && k == &key_c);
                            if already {
                                this.canvas_open_slot_menu = None;
                            } else {
                                this.canvas_open_slot_menu = Some((idx, key_c.clone()));
                            }
                            this.load_selected_step_trial(cx);
                            cx.notify();
                        }))
                        .when(hl, |d| {
                            d.child(
                                div()
                                    .w(px((6.0 * s).max(4.5)))
                                    .h(px((6.0 * s).max(4.5)))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(c(p.accent)),
                            )
                        })
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_color(c(p.ink_muted))
                                .child(human_lbl),
                        )
                        .child(div().flex_shrink_0().text_color(c(p.ink_muted)).child("·"))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_medium()
                                .text_color(c(p.ink))
                                .child(val_txt),
                        )
                        .child(if is_enum {
                            lucide_icon(
                                if is_menu_open { "chevron-up" } else { "chevron-down" },
                                (12.5 * s).max(9.0),
                                p.ink_muted,
                            )
                        } else {
                            lucide_icon(
                                "sparkles",
                                (11.5 * s).max(8.5),
                                p.ink_muted,
                            )
                        }),
                );
            }

            // 完整自然换行摘要（清晰正文字号 + 高对比次级银白字，告别蚂蚁小字）
            let body_box = div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .px(px(px_card))
                .pb(px(9.0 * s))
                .v_flex()
                .justify_between()
                .child(
                    div()
                        .w_full()
                        .text_size(px((12.5 * s).max(10.0)))
                        .line_height(px((18.0 * s).max(14.0)))
                        .text_color(c(p.ink_secondary))
                        .child(summary),
                )
                .when(!node.bound_input_keys.is_empty(), |d| d.child(slot_list));

            // 3. 节点底栏（清晰状态与直达操作）
            let foot_row = div()
                .h(px(38.0 * s))
                .flex_shrink_0()
                .border_t_1()
                .border_color(c(p.line_soft))
                .px(px(px_card))
                .h_flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap(px(5.0 * s))
                        .text_size(px((12.0 * s).max(9.5)))
                        .when(!dur_txt.is_empty(), |d| {
                            d.child(lucide_icon("check", (13.0 * s).max(9.5), p.ok))
                                .child(
                                    div()
                                        .font_family(MONO_FONT)
                                        .text_color(c(p.ink_secondary))
                                        .child(dur_txt.clone()),
                                )
                        })
                        .when(dur_txt.is_empty(), |d| {
                            d.child(div().text_color(c(p.ink_muted)).child("未试跑"))
                        }),
                )
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap(px(10.0 * s))
                        .child(
                            div()
                                .id(SharedString::from(format!("dag-inspect-{idx}")))
                                .cursor_pointer()
                                .h(px(26.0 * s))
                                .px(px(5.0 * s))
                                .rounded(px(5.0 * s))
                                .h_flex()
                                .items_center()
                                .gap(px(4.0 * s))
                                .text_size(px((12.0 * s).max(9.5)))
                                .text_color(c(p.ink_secondary))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.canvas_open_slot_menu = None;
                                    this.selected_step_idx = idx;
                                    this.inspector_source_tab = false;
                                    this.active_modal = AuthorModal::StepInspector { step_idx: idx };
                                    cx.notify();
                                }))
                                .child(lucide_icon("book-open", (12.5 * s).max(9.0), p.ink_secondary))
                                .child("详解"),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("dag-run-{idx}")))
                                .cursor_pointer()
                                .h(px(26.0 * s))
                                .px(px(6.0 * s))
                                .rounded(px(5.0 * s))
                                .h_flex()
                                .items_center()
                                .gap(px(4.0 * s))
                                .text_size(px((12.0 * s).max(9.5)))
                                .font_medium()
                                .text_color(c(if sel { p.accent } else { p.ink_secondary }))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.canvas_open_slot_menu = None;
                                    this.selected_step_idx = idx;
                                    this.dock_tab = AuthorDockTab::Trial;
                                    this.prefs.author_logs_collapsed = false;
                                    this.run_step_trial(false, cx);
                                }))
                                .child(lucide_icon(
                                    "play",
                                    (11.5 * s).max(8.5),
                                    if sel { p.accent } else { p.ink_muted },
                                ))
                                .child("试跑"),
                        ),
                );

            let card_el = div()
                .id(SharedString::from(format!("dag-node-{idx}")))
                .absolute()
                .left(px(tx + ln.x * s))
                .top(px(ty + ln.y * s))
                .w(px(card_w))
                .h(px(card_h))
                .cursor_pointer()
                .rounded(px(12.0 * s))
                .overflow_hidden()
                .bg(c(if sel { p.surface_soft } else { p.surface }))
                // Linear / Figma 式高克制聚焦：未选中极细静默框 + 选中亮银白清晰聚焦环（零荧光绿框污染）
                .when(sel, |d| d.border_1().border_color(c(p.ink)).shadow_lg())
                .when(!sel, |d| d.border_1().border_color(c(p.border_strong)).shadow_md())
                .when(is_bypassed, |d| d.opacity(0.55))
                .v_flex()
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
                    this.canvas_open_slot_menu = None;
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
                .child(header_row)
                .child(body_box)
                .child(foot_row);

            world = world.child(card_el);
        }

        // ===== 渲染 356×88 立体下挂资料仓卡片（清晰投影 + 完整不截断标题与说明） =====
        for (vi, vg) in vaults.iter().enumerate() {
            let Some(ln) = nodes.get(vg.step_idx) else {
                continue;
            };
            let v = &vg.vault;
            let vid = v["id"].as_str().unwrap_or("").to_owned();
            let vtitle = v["title"].as_str().unwrap_or(&vid).to_owned();
            let vdesc = v["description"]
                .as_str()
                .filter(|x| !x.trim().is_empty())
                .unwrap_or("外挂资料仓 · 点击查看人类可读内容")
                .to_owned();
            let vkind = vg.kind.clone();
            let (v_icon, bar_col, kind_lbl) = match vkind.as_str() {
                "datastore" => ("database", p.ok, "SQLite"),
                "media" | "media_vault" => ("images", p.warn, "媒体仓"),
                "workbench" => ("sliders-horizontal", p.info, "工作台"),
                _ => ("folder-open", p.violet, "文档仓"),
            };

            let vx = ln.x + (NODE_W - VAULT_W) * 0.5;
            let vy = ln.y
                + NODE_H
                + VAULT_GAP
                + (vg.stack_rank as f32) * (VAULT_H + 10.0);

            let vid_c = vid.clone();
            let vtitle_c = vtitle.clone();
            let vkind_c = vkind.clone();

            world = world.child(
                div()
                    .id(SharedString::from(format!("dag-vault-{}-{vi}", vg.step_idx)))
                    .absolute()
                    .left(px(tx + vx * s))
                    .top(px(ty + vy * s))
                    .w(px(VAULT_W * s))
                    .h(px(VAULT_H * s))
                    .cursor_pointer()
                    .rounded(px(9.0 * s))
                    .overflow_hidden()
                    .bg(c(p.vault_bg))
                    .border_1()
                    .border_color(c(p.border))
                    .shadow_sm()
                    .px(px(12.0 * s))
                    .py(px(7.0 * s))
                    .h_flex()
                    .items_center()
                    .gap(px(9.0 * s))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.canvas_open_slot_menu = None;
                        if this.picker_mode {
                            this.pick_target_for_ai(
                                format!("资料仓 · {vtitle_c}"),
                                json!({"kind": "vault", "vault_id": vid_c, "vault_kind": vkind_c}),
                                cx,
                            );
                            return;
                        }
                        this.open_vault_modal(vid_c.clone(), vtitle_c.clone(), &vkind_c, cx);
                    }))
                    .child(lucide_icon(v_icon, (15.5 * s).max(11.0), bar_col))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .v_flex()
                            .gap(px(3.0 * s))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(6.0 * s))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px((13.0 * s).max(10.0)))
                                            .font_semibold()
                                            .text_color(c(p.ink))
                                            .child(vtitle),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .font_family(MONO_FONT)
                                            .text_size(px((10.5 * s).max(8.5)))
                                            .text_color(c(p.ink_muted))
                                            .child(kind_lbl),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .text_size(px((11.5 * s).max(9.5)))
                                    .line_height(px((15.8 * s).max(12.5)))
                                    .text_color(c(p.ink_secondary))
                                    .child(vdesc),
                            ),
                    )
                    .child(lucide_icon("arrow-up-right", (13.0 * s).max(7.0), p.ink_muted)),
            );
        }

        // ===== 渲染连线中点验收停顿口 =====
        for (gi, (from_idx, from_id, mx, my, has_gate)) in gate_pills.into_iter().enumerate() {
            let fid_p = from_id.clone();
            let pill = if has_gate {
                div()
                    .id(SharedString::from(format!("dag-gate-{gi}-{from_idx}")))
                    .absolute()
                    .left(px(mx - 34.0 * s))
                    .top(px(my - 12.0 * s))
                    .cursor_pointer()
                    .h(px((24.0 * s).max(18.0)))
                    .px(px((9.0 * s).max(6.0)))
                    .rounded_full()
                    .bg(c(p.warn_soft))
                    .border_1()
                    .border_color(c(p.warn_border))
                    .shadow_sm()
                    .h_flex()
                    .items_center()
                    .gap(px(4.0 * s))
                    .text_size(px((10.5 * s).max(8.0)))
                    .font_semibold()
                    .text_color(c(p.warn))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.picker_mode {
                            this.pick_target_for_ai(
                                format!("验收停顿口 · {fid_p}"),
                                json!({"kind": "gate", "step_id": fid_p}),
                                cx,
                            );
                            return;
                        }
                        this.toggle_step_pause_gate(from_id.clone(), cx);
                    }))
                    .child(lucide_icon("hand", (10.5 * s).max(7.5), p.warn))
                    .child("停顿验收")
            } else {
                let hit = (22.0 * s).max(16.0);
                let dot_sz = (9.0 * s).max(6.5);
                div()
                    .id(SharedString::from(format!("dag-gate-{gi}-{from_idx}")))
                    .absolute()
                    .left(px(mx - hit * 0.5))
                    .top(px(my - hit * 0.5))
                    .w(px(hit))
                    .h(px(hit))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.picker_mode {
                            this.pick_target_for_ai(
                                format!("连线直通 · {fid_p}"),
                                json!({"kind": "gate", "step_id": fid_p}),
                                cx,
                            );
                            return;
                        }
                        this.toggle_step_pause_gate(from_id.clone(), cx);
                    }))
                    .child(
                        div()
                            .w(px(dot_sz))
                            .h(px(dot_sz))
                            .rounded_full()
                            .bg(c(p.surface))
                            .border_1()
                            .border_color(c(p.border_strong)),
                    )
            };
            world = world.child(pill);
        }

        // ===== 安静无框左上角画布元信息（1:1 复刻设计图 `Canvas.tsx`） =====
        let active_preset_name = active_preset
            .as_ref()
            .and_then(|pr| pr["name"].as_str())
            .unwrap_or("默认方案");
        let dirty_hint = if self.dirty_preset {
            format!("{active_preset_name} · 未保存")
        } else {
            active_preset_name.to_owned()
        };
        world = world.child(
            div()
                .absolute()
                .left(px(16.))
                .top(px(12.))
                .h_flex()
                .items_center()
                .gap(px(6.))
                .font_family(MONO_FONT)
                .text_size(px(11.5))
                .text_color(c(p.ink_muted))
                .child(dirty_hint)
                .child("·")
                .child(format!("{} 步", self.metro_nodes.len()))
                .when(!self.pause_steps.is_empty(), |d| {
                    d.child("·")
                        .child(div().text_color(c(p.warn)).child(format!("{} 处停顿验收", self.pause_steps.len())))
                }),
        );

        // ===== 最高层级：画布节点原地浮层下拉菜单（真实可点选 + AI 定制入口） =====
        if let Some((open_idx, open_key)) = self.canvas_open_slot_menu.clone() {
            if let (Some(ln), Some(node)) = (
                nodes.iter().find(|n| n.idx == open_idx),
                self.metro_nodes.get(open_idx),
            ) {
                let slot_pos_in_node = node
                    .bound_input_keys
                    .iter()
                    .position(|k| k == &open_key)
                    .unwrap_or(0);
                let pop_w = 376.0_f32;
                let (vw, vh) = self.canvas_viewport_size;
                let max_w = if vw > 420.0 { vw } else { 1160.0 };
                let max_h = if vh > 240.0 { vh } else { 520.0 };
                let raw_left = tx + ln.x * s + 12.0 * s;
                let pop_left = raw_left.clamp(14.0, (max_w - pop_w - 14.0).max(14.0));
                let anchor_y = ty + ln.y * s + (134.0 + (slot_pos_in_node as f32) * 32.0) * s;
                let pop_top = if anchor_y + 344.0 > max_h {
                    (max_h - 350.0).max(12.0)
                } else {
                    anchor_y.max(12.0)
                };

                let meta_obj = input_meta.and_then(|m| m.get(&open_key));
                let full_lbl = meta_obj
                    .and_then(|im| im["label"].as_str())
                    .map(|l| l.split('（').next().unwrap_or(l).trim().to_owned())
                    .filter(|l| !l.is_empty())
                    .unwrap_or_else(|| open_key.clone());
                let full_desc = meta_obj
                    .and_then(|im| im["description"].as_str().or_else(|| im["help"].as_str()))
                    .unwrap_or("")
                    .to_owned();
                let choices: Vec<String> = card_inputs_arr
                    .and_then(|arr| arr.iter().find(|i| i["key"].as_str() == Some(open_key.as_str())))
                    .and_then(|i| i["choices"].as_array())
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
                    .unwrap_or_default();
                let cur_raw = self
                    .effective_inputs
                    .get(&open_key)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();

                let step_lbl = node.label.clone();
                let step_id = node.id.clone();
                let lbl_for_ai = full_lbl.clone();
                let key_for_ai = open_key.clone();
                let cur_human_for_ai = human_scalar_value(&open_key, &cur_raw, input_meta);

                let mut pop_card = div()
                    .id("canvas-slot-popover")
                    .absolute()
                    .left(px(pop_left))
                    .top(px(pop_top))
                    .w(px(pop_w))
                    .max_h(px(340.))
                    .rounded(px(12.))
                    .bg(c(p.surface))
                    .border_1()
                    .border_color(c(p.border_strong))
                    .shadow_lg()
                    .overflow_hidden()
                    .v_flex()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(|_, _, cx| cx.stop_propagation())
                    // 浮层头部
                    .child(
                        div()
                            .flex_shrink_0()
                            .px(px(14.))
                            .py(px(10.))
                            .bg(c(p.rail))
                            .border_b_1()
                            .border_color(c(p.border))
                            .h_flex()
                            .items_start()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .v_flex()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_semibold()
                                            .text_color(c(p.ink))
                                            .child(full_lbl.clone()),
                                    )
                                    .when(!full_desc.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_size(px(11.5))
                                                .line_height(px(16.5))
                                                .text_color(c(p.ink_muted))
                                                .child(full_desc),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .id("canvas-slot-pop-close")
                                    .cursor_pointer()
                                    .w(px(22.))
                                    .h(px(22.))
                                    .rounded(px(5.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(14.))
                                    .text_color(c(p.ink_muted))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.canvas_open_slot_menu = None;
                                        cx.notify();
                                    }))
                                    .child("×"),
                            ),
                    );

                if choices.len() > 1 {
                    // 真实可点击枚举选项列表（给明确高度防止 Taffy auto-height 折叠，完整中文说明，零截断！）
                    let list_h = ((choices.len() as f32) * 44.0 + 16.0).clamp(96.0, 224.0);
                    pop_card = pop_card.child(
                        div()
                            .h(px(list_h))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .child(
                                div()
                                    .size_full()
                                    .p(px(6.))
                                    .v_flex()
                                    .gap(px(3.))
                                    .children(choices.into_iter().enumerate().map(|(ci, cv)| {
                                        let clbl = human_scalar_value(&open_key, &cv, input_meta);
                                        let act = cv == cur_raw;
                                        let k_set = open_key.clone();
                                        let v_set = cv.clone();
                                        let lbl_toast = full_lbl.clone();
                                        let clbl_toast = clbl.clone();
                                        div()
                                            .id(SharedString::from(format!("canvas-enum-choice-{ci}")))
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(8.))
                                            .rounded(px(7.))
                                            .bg(c(if act { p.accent_soft } else { p.surface }))
                                            .border_1()
                                            .border_color(c(if act { p.accent_border } else { p.surface }))
                                            .h_flex()
                                            .items_start()
                                            .justify_between()
                                            .gap(px(8.))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.canvas_open_slot_menu = None;
                                                this.set_slot_scalar(&k_set, v_set.clone(), window, cx);
                                                let short_t = clbl_toast
                                                    .split('（')
                                                    .next()
                                                    .unwrap_or(&clbl_toast)
                                                    .trim();
                                                this.set_toast(
                                                    format!("已切换「{lbl_toast}」为「{short_t}」"),
                                                    cx,
                                                );
                                            }))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_size(px(12.))
                                                    .line_height(px(17.5))
                                                    .font_medium()
                                                    .text_color(c(if act { p.ink } else { p.ink_secondary }))
                                                    .child(clbl),
                                            )
                                            .when(act, |d| {
                                                d.child(
                                                    div()
                                                        .pt(px(2.))
                                                        .flex_shrink_0()
                                                        .child(lucide_icon("check", 13.0, p.accent)),
                                                )
                                            })
                                    }))
                                    .overflow_y_scrollbar(),
                            ),
                    );
                } else {
                    // 非枚举设置项：AI 优先清晰展示（零手写输入框！）
                    let tags = parse_keyword_tags(&cur_raw);
                    let is_kw = open_key.contains("keyword") || tags.len() > 1;
                    pop_card = pop_card.child(
                        div()
                            .p(px(14.))
                            .v_flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_medium()
                                    .text_color(c(p.ink_muted))
                                    .child("当前生效内容"),
                            )
                            .when(is_kw && !tags.is_empty(), |d| {
                                d.child(
                                    div().flex().flex_wrap().gap(px(6.)).children(tags.into_iter().map(|t| {
                                        div()
                                            .px(px(9.))
                                            .py(px(4.))
                                            .rounded(px(6.))
                                            .bg(c(p.slot_bg))
                                            .border_1()
                                            .border_color(c(p.border))
                                            .text_size(px(12.))
                                            .text_color(c(p.ink))
                                            .child(t)
                                    })),
                                )
                            })
                            .when(!is_kw || cur_raw.trim().is_empty(), |d| {
                                d.child(
                                    div()
                                        .px(px(11.))
                                        .py(px(8.))
                                        .rounded(px(7.))
                                        .bg(c(p.recess))
                                        .text_size(px(12.5))
                                        .line_height(px(18.5))
                                        .text_color(c(p.ink))
                                        .child(human_scalar_value(&open_key, &cur_raw, input_meta)),
                                )
                            }),
                    );
                }

                // 浮层底栏：一键交由 AI 调整（无需手写任何参数）
                pop_card = pop_card.child(
                    div()
                        .flex_shrink_0()
                        .px(px(12.))
                        .py(px(9.))
                        .bg(c(p.rail))
                        .border_t_1()
                        .border_color(c(p.border))
                        .h_flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(c(p.ink_muted))
                                .child("无需手写参数，直接告诉 AI"),
                        )
                        .child(
                            div()
                                .id("canvas-slot-ask-ai")
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let prefill = format!(
                                        "帮我修改步骤「{step_lbl}」的「{lbl_for_ai}」（当前是：{cur_human_for_ai}），我想改成："
                                    );
                                    this.ask_ai_with_context(
                                        format!("{step_lbl} · {lbl_for_ai}"),
                                        json!({
                                            "kind": "slot",
                                            "step_id": step_id,
                                            "input_key": key_for_ai
                                        }),
                                        prefill,
                                        false,
                                        window,
                                        cx,
                                    );
                                }))
                                .child(
                                    btn_mono(Some("bot"), "让 AI 帮我改这项", p)
                                        .h(px(26.))
                                        .px(px(10.))
                                        .text_size(px(11.5)),
                                ),
                        ),
                );

                world = world.child(pop_card);
            }
        }

        // ===== 32px 画布底栏 =====
        let zoom_pct = (self.canvas_scale * 100.0).round() as i32;
        let has_drag_offsets = !self.node_drag_offsets.is_empty();
        let canvas_footer = div()
            .h(px(32.))
            .flex_shrink_0()
            .px(px(12.))
            .bg(c(p.page))
            .h_flex()
            .items_center()
            .justify_between()
            .text_size(px(12.))
            .text_color(c(p.ink_muted))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap(px(2.))
                    .child(
                        div()
                            .id("dag-zoom-out")
                            .cursor_pointer()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let (vw, vh) = this.canvas_viewport_size;
                                this.zoom_canvas_at(
                                    this.canvas_scale / 1.2,
                                    if vw > 100.0 { vw * 0.5 } else { 500.0 },
                                    if vh > 100.0 { vh * 0.5 } else { 240.0 },
                                );
                                cx.notify();
                            }))
                            .child(lucide_icon("minus", 12.5, p.ink_secondary)),
                    )
                    .child(
                        div()
                            .id("dag-zoom-100")
                            .cursor_pointer()
                            .w(px(46.))
                            .h(px(24.))
                            .rounded(px(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_family(MONO_FONT)
                            .text_size(px(11.5))
                            .text_color(c(p.ink))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let (vw, vh) = this.canvas_viewport_size;
                                this.zoom_canvas_at(
                                    1.0,
                                    if vw > 100.0 { vw * 0.5 } else { 500.0 },
                                    if vh > 100.0 { vh * 0.5 } else { 240.0 },
                                );
                                cx.notify();
                            }))
                            .child(format!("{zoom_pct}%")),
                    )
                    .child(
                        div()
                            .id("dag-zoom-in")
                            .cursor_pointer()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let (vw, vh) = this.canvas_viewport_size;
                                this.zoom_canvas_at(
                                    this.canvas_scale * 1.2,
                                    if vw > 100.0 { vw * 0.5 } else { 500.0 },
                                    if vh > 100.0 { vh * 0.5 } else { 240.0 },
                                );
                                cx.notify();
                            }))
                            .child(lucide_icon("plus", 12.5, p.ink_secondary)),
                    )
                    .child(div().mx(px(6.)).w(px(1.)).h(px(12.)).bg(c(p.border)))
                    .child(
                        div()
                            .id("dag-zoom-fit")
                            .cursor_pointer()
                            .h(px(24.))
                            .px(px(6.))
                            .rounded(px(4.))
                            .h_flex()
                            .items_center()
                            .gap(px(5.))
                            .text_color(c(p.ink_secondary))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.canvas_layout_manual = false;
                                this.fit_canvas_to_content();
                                cx.notify();
                            }))
                            .child(lucide_icon("maximize", 12.0, p.ink_secondary))
                            .child("适配全图"),
                    )
                    .child(div().mx(px(6.)).w(px(1.)).h(px(12.)).bg(c(p.border)))
                    .child(
                        div()
                            .id("dag-layout-horiz")
                            .cursor_pointer()
                            .px(px(5.))
                            .py(px(2.))
                            .rounded(px(4.))
                            .font_medium()
                            .text_color(c(if !self.canvas_serpentine { p.ink } else { p.ink_muted }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.canvas_layout_manual = true;
                                this.canvas_serpentine = false;
                                this.node_drag_offsets.clear();
                                this.fit_canvas_to_content();
                                cx.notify();
                            }))
                            .child("横向"),
                    )
                    .child(div().px(px(2.)).text_color(c(p.ink_muted)).child("/"))
                    .child(
                        div()
                            .id("dag-layout-snake")
                            .cursor_pointer()
                            .px(px(5.))
                            .py(px(2.))
                            .rounded(px(4.))
                            .font_medium()
                            .text_color(c(if self.canvas_serpentine { p.ink } else { p.ink_muted }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.canvas_layout_manual = true;
                                this.canvas_serpentine = true;
                                this.node_drag_offsets.clear();
                                this.fit_canvas_to_content();
                                cx.notify();
                            }))
                            .child("蛇形"),
                    )
                    .when(has_drag_offsets, |d| {
                        d.child(div().mx(px(6.)).w(px(1.)).h(px(12.)).bg(c(p.border)))
                            .child(
                                div()
                                    .id("dag-reset-pos")
                                    .cursor_pointer()
                                    .h(px(24.))
                                    .px(px(6.))
                                    .rounded(px(4.))
                                    .h_flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .text_color(c(p.ink_secondary))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.node_drag_offsets.clear();
                                        this.fit_canvas_to_content();
                                        cx.notify();
                                    }))
                                    .child(lucide_icon("rotate-ccw", 11.5, p.ink_muted))
                                    .child("重排"),
                            )
                    }),
            )
            .child(div().text_size(px(11.5)).text_color(c(p.ink_muted)).child("点击卡片内选项可直接切换 · 滚轮缩放 · 拖空白平移"));

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .v_flex()
            .child(world)
            .child(canvas_footer)
    }
}
