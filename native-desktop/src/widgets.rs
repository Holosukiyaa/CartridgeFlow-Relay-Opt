//! 复用精密机械 UI 微件库（无 macOS 三点、1px 细线、等宽数字、语义状态点、原生可选中 Markdown 富文本、SRT 字幕解析、Base64 与时区辅助）。
use crate::theme::{CfPalette, c};
use gpui_kit::component::StyledExt;
use gpui_kit::component::text::TextView;
use gpui_kit::{
    AnyElement, Div, ElementId, IntoElement, ParentElement, SharedString, Styled, Svg, div, px, svg,
};
use serde_json::Value;

/// 统一 Lucide 1.5px 精密线性矢量图标（单色主题着色，支持任意尺寸与画布严格等比缩放）。
pub fn lucide_icon(name: &'static str, size_px: f32, color_hex: u32) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .flex_shrink_0()
        .size(px(size_px))
        .text_color(c(color_hex))
}

/// 图标 + 文案紧凑水平组合（用于顶栏按钮、底栏开关与弹窗操作区）。
pub fn icon_label(
    icon_name: &'static str,
    size_px: f32,
    icon_color: u32,
    text: impl Into<SharedString>,
    gap_px: f32,
) -> Div {
    div()
        .h_flex()
        .items_center()
        .gap(px(gap_px))
        .child(lucide_icon(icon_name, size_px, icon_color))
        .child(text.into())
}

/// 带 Lucide 矢量图标的轻胶囊徽章（克制单色描边）。
pub fn micro_icon_badge(
    icon_name: &'static str,
    text: impl Into<SharedString>,
    fg: u32,
    bg_hex: u32,
    border_hex: u32,
) -> Div {
    div()
        .flex_shrink_0()
        .px(px(7.))
        .py(px(2.))
        .rounded(px(5.))
        .bg(c(bg_hex))
        .border_1()
        .border_color(c(border_hex))
        .h_flex()
        .items_center()
        .gap(px(4.))
        .text_xs()
        .text_color(c(fg))
        .child(lucide_icon(icon_name, 11.5, fg))
        .child(text.into())
}

/// 6px 精密 LED 语义状态点。
pub fn status_dot(hex: u32) -> Div {
    div().w(px(6.)).h(px(6.)).rounded_full().bg(c(hex))
}

/// 精密机械读数簇（小号淡灰微标签 + 等宽加粗数值）。
pub fn metric_cluster(label: impl Into<SharedString>, value: impl Into<SharedString>, p: CfPalette) -> Div {
    div()
        .h_flex()
        .items_center()
        .gap(px(5.))
        .child(div().text_xs().text_color(c(p.ink_muted)).child(label.into()))
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(c(p.ink))
                .child(value.into()),
        )
}

/// 1px 竖向细分隔线。
pub fn v_hairline(p: CfPalette) -> Div {
    div().w(px(1.)).h(px(14.)).bg(c(p.border))
}

/// 轻胶囊徽章（克制单色描边）。
pub fn micro_badge(text: impl Into<SharedString>, fg: u32, bg_hex: u32, border_hex: u32) -> Div {
    div()
        .px(px(7.))
        .py(px(2.))
        .rounded(px(5.))
        .bg(c(bg_hex))
        .border_1()
        .border_color(c(border_hex))
        .text_xs()
        .text_color(c(fg))
        .child(text.into())
}

/// 原生可选中、可 `Ctrl+C` 复制的完整 Markdown 视图（无 260 行截断，支持标题/加粗/行内代码/围栏代码块/表格/引用/链接）。
pub fn selectable_markdown(id: impl Into<ElementId>, md: impl Into<SharedString>) -> AnyElement {
    TextView::markdown(id, md)
        .selectable(true)
        .text_xs()
        .line_height(px(20.))
        .into_any_element()
}

/// 原生可选中、带等宽语法块的代码 / JSON / 原始文本查看器。
pub fn selectable_code_block(id: impl Into<ElementId>, lang: &str, code: &str) -> AnyElement {
    let fence = if code.contains("```") { "~~~~" } else { "```" };
    let body = format!("{fence}{lang}\n{code}\n{fence}");
    TextView::markdown(id, body)
        .selectable(true)
        .text_xs()
        .line_height(px(18.))
        .into_any_element()
}

/// 兼容旧调用的轻量 Markdown 渲染器（取消 260 行硬截断、保留代码与表格可读性）。
pub fn render_markdown_blocks(md: &str, p: CfPalette) -> Div {
    let mut col = div().v_flex().gap(px(6.)).min_w_0();
    let mut in_code = false;
    let mut code_buf = String::new();

    for raw_line in md.lines() {
        let line = raw_line.trim_end();
        if line.trim_start().starts_with("```") {
            if in_code {
                col = col.child(
                    div()
                        .p(px(10.))
                        .rounded(px(6.))
                        .bg(c(p.rail))
                        .border_1()
                        .border_color(c(p.border))
                        .text_xs()
                        .text_color(c(p.ink_secondary))
                        .child(std::mem::take(&mut code_buf)),
                );
                in_code = false;
            } else {
                in_code = true;
                code_buf.clear();
            }
            continue;
        }
        if in_code {
            if !code_buf.is_empty() {
                code_buf.push('\n');
            }
            code_buf.push_str(line);
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "---" || trimmed == "***" {
            col = col.child(div().w_full().h(px(1.)).my(px(4.)).bg(c(p.border)));
            continue;
        }
        let cleaned = trimmed.replace("**", "").replace('`', "");
        if let Some(h1) = cleaned.strip_prefix("# ") {
            col = col.child(
                div()
                    .pt(px(6.))
                    .text_base()
                    .font_semibold()
                    .text_color(c(p.ink))
                    .child(h1.to_owned()),
            );
        } else if let Some(h2) = cleaned.strip_prefix("## ") {
            col = col.child(
                div()
                    .pt(px(8.))
                    .pb(px(2.))
                    .border_b_1()
                    .border_color(c(p.recess))
                    .text_sm()
                    .font_semibold()
                    .text_color(c(p.ink))
                    .child(h2.to_owned()),
            );
        } else if let Some(h3) = cleaned.strip_prefix("### ") {
            col = col.child(
                div()
                    .pt(px(4.))
                    .text_xs()
                    .font_semibold()
                    .text_color(c(p.accent))
                    .child(h3.to_owned()),
            );
        } else if let Some(quote) = cleaned.strip_prefix("> ") {
            col = col.child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(4.))
                    .bg(c(p.rail))
                    .border_l_2()
                    .border_color(c(p.accent))
                    .text_xs()
                    .text_color(c(p.ink_secondary))
                    .child(quote.to_owned()),
            );
        } else if cleaned.starts_with("- ") || cleaned.starts_with("* ") {
            col = col.child(
                div()
                    .pl(px(10.))
                    .text_xs()
                    .line_height(px(20.))
                    .text_color(c(p.ink_secondary))
                    .child(format!("• {}", &cleaned[2..])),
            );
        } else {
            col = col.child(
                div()
                    .text_xs()
                    .line_height(px(20.))
                    .text_color(c(p.ink_secondary))
                    .child(cleaned),
            );
        }
    }
    if in_code && !code_buf.is_empty() {
        col = col.child(
            div()
                .p(px(10.))
                .rounded(px(6.))
                .bg(c(p.rail))
                .text_xs()
                .child(code_buf),
        );
    }
    col
}

/// 解析 `.srt` / `.vtt` 字幕条目，返回 `(序号, 时间码, 台词)`。
pub fn parse_srt_cues(raw: &str) -> Vec<(String, String, String)> {
    let mut cues = Vec::new();
    let normalized = raw.replace("\r\n", "\n");
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && *l != "WEBVTT")
            .collect();
        if lines.is_empty() {
            continue;
        }
        if let Some(ts_pos) = lines.iter().position(|l| l.contains("-->")) {
            let idx = if ts_pos > 0 {
                lines[ts_pos - 1].to_owned()
            } else {
                (cues.len() + 1).to_string()
            };
            let tc = lines[ts_pos].replace(',', ".");
            let text = lines[ts_pos + 1..].join(" ");
            if !text.is_empty() {
                cues.push((idx, tc, text));
            }
        }
    }
    cues
}

/// 解包管家偶尔直接吐出的 JSON 字符串回复（对齐 WebView `unwrapStewardMessageText`）。
pub fn unwrap_steward_message(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
            for key in ["reply", "message", "summary", "answer", "content", "text"] {
                if let Some(s) = v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                    return s.to_owned();
                }
            }
        }
    }
    raw.to_owned()
}

/// 获取本机实时时区偏移（分钟，替代硬编码 480）。
pub fn local_tz_offset_mins() -> i32 {
    chrono::Local::now().offset().local_minus_utc() / 60
}

/// 零依赖标准 Base64 编码（用于通过原生文件选择器上传共享媒体仓/人工接力/聊天附件）。
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// 给源码加上等宽行号，供代码查看器直接展示与选中复制。
pub fn format_numbered_code(content: &str) -> String {
    let total = content.lines().count().max(1);
    let width = total.to_string().len().max(3);
    content
        .lines()
        .enumerate()
        .map(|(i, line)| format!("{:>width$} | {line}", i + 1))
        .collect::<Vec<_>>()
        .join("\n")
}
