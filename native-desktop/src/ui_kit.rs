//! Figma Make 共享 UI 原语（1:1 映射 `运行台.zip/src/components/ui.tsx` 与 `设计台.zip/src/app/ui.tsx`）。
//! 严守 GPUI 边界规则：所有竖向强调条均使用独立子 `div()`（绝不覆写四边 border_color）；所有图标仅使用已验证 Lucide SVG。

use crate::theme::{CfPalette, c};
use crate::widgets::lucide_icon;
use gpui_kit::component::StyledExt;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{Div, ParentElement, SharedString, Styled, div, px, relative};

/// 独立 3px 竖向强调条（替代 border_l_3 防止 GPUI 单色 border_color 污染四边）。
pub fn lav_pill(height: f32, color: u32) -> Div {
    div()
        .w(px(3.))
        .h(px(height))
        .flex_shrink_0()
        .rounded_full()
        .bg(c(color))
}

/// 卡片左侧绝对定位 3px 竖条（适配任意高度卡片，对齐 `Canvas.tsx` Vault / `Modals.tsx` AnatomyCol & Deploy Card）。
pub fn left_bar(inset_y: f32, left: f32, width: f32, color: u32) -> Div {
    div()
        .absolute()
        .left(px(left))
        .top(px(inset_y))
        .bottom(px(inset_y))
        .w(px(width))
        .rounded_full()
        .bg(c(color))
}

/// 6px 状态圆点（对齐 Figma `Dot`）。
pub fn dot(color: u32) -> Div {
    div()
        .w(px(6.))
        .h(px(6.))
        .flex_shrink_0()
        .rounded_full()
        .bg(c(color))
}

/// 34x20 开关滑块（对齐 Figma `Toggle` / `Switch`）。
pub fn toggle_pill(on: bool, p: CfPalette) -> Div {
    div()
        .w(px(34.))
        .h(px(20.))
        .flex_shrink_0()
        .rounded_full()
        .p(px(2.))
        .bg(c(if on { p.accent } else { p.track }))
        .h_flex()
        .items_center()
        .when(on, |d| d.justify_end())
        .child(
            div()
                .w(px(16.))
                .h(px(16.))
                .rounded_full()
                .bg(c(if on { p.run_fg } else { p.surface })),
        )
}

/// 2.5px 极细水平进度段（对齐 `Overview.tsx` `Segment`）。
pub fn progress_segment(
    pct: f32,
    caption: &str,
    value: String,
    bar_color: u32,
    p: CfPalette,
) -> Div {
    let frac = pct.clamp(0.0, 1.0);
    div()
        .flex_1()
        .min_w_0()
        .v_flex()
        .gap(px(10.))
        .child(
            div()
                .w_full()
                .h(px(2.5))
                .rounded_full()
                .bg(c(p.track))
                .overflow_hidden()
                .when(frac > 0.001, |d| {
                    d.child(
                        div()
                            .h_full()
                            .w(relative(frac))
                            .rounded_full()
                            .bg(c(bar_color)),
                    )
                }),
        )
        .child(
            div()
                .h_flex()
                .items_baseline()
                .gap(px(6.))
                .text_size(px(12.))
                .child(div().flex_shrink_0().text_color(c(p.ink_muted)).child(caption.to_owned()))
                .child(div().flex_shrink_0().text_color(c(p.ink_muted)).child("·"))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_medium()
                        .text_color(c(p.ink_secondary))
                        .child(value),
                ),
        )
}

/// 大号 KPI 统计列（24px 粗体数字 + 11px 标签/副标 + 可选 7 柱迷你走势图，对齐 `Overview.tsx` `Kpi` + `Spark`）。
pub fn kpi_block(
    label: &str,
    value: String,
    unit: Option<&str>,
    delta: String,
    spark: Option<&[u32]>,
    val_color: Option<u32>,
    p: CfPalette,
) -> Div {
    let left = div()
        .v_flex()
        .min_w_0()
        .child(
            div()
                .text_size(px(11.))
                .font_medium()
                .text_color(c(p.ink_muted))
                .child(label.to_owned()),
        )
        .child(
            div()
                .mt(px(8.))
                .h_flex()
                .items_baseline()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(24.))
                        .line_height(px(26.))
                        .font_bold()
                        .text_color(c(val_color.unwrap_or(p.ink)))
                        .child(value),
                )
                .when_some(unit, |d, u| {
                    d.child(div().text_size(px(12.)).text_color(c(p.ink_muted)).child(u.to_owned()))
                }),
        )
        .child(
            div()
                .mt(px(8.))
                .text_size(px(11.))
                .text_color(c(p.ink_muted))
                .child(delta),
        );

    let mut row = div()
        .flex_1()
        .min_w_0()
        .h_flex()
        .items_end()
        .justify_between()
        .gap(px(12.))
        .child(left);

    if let Some(bars) = spark {
        if !bars.is_empty() {
            let max_v = bars.iter().copied().max().unwrap_or(1).max(1) as f32;
            let len = bars.len();
            let spark_el = div()
                .h(px(28.))
                .flex_shrink_0()
                .h_flex()
                .items_end()
                .gap(px(3.))
                .children(bars.iter().enumerate().map(|(i, &v)| {
                    let h_px = (28.0 * (v as f32 / max_v)).max(4.0);
                    let col = if i + 1 == len { p.accent } else { p.border_strong };
                    div()
                        .w(px(5.))
                        .h(px(h_px))
                        .rounded(px(1.5))
                        .bg(c(col))
                }));
            row = row.child(spark_el);
        }
    }
    row
}

/// 18px 紧凑活动条（对齐 `Overview.tsx` `ActivityStrip`：0=空, -1=异常琥珀, >0=成功高度）。
pub fn mini_activity_strip(counts: &[i32], paused: bool, p: CfPalette) -> Div {
    let mut strip = div()
        .h(px(18.))
        .flex_shrink_0()
        .h_flex()
        .items_end()
        .gap(px(2.5));
    if paused {
        strip = strip.opacity(0.45);
    }
    strip.children(counts.iter().map(|&v| {
        let (h_px, col) = if v == 0 {
            (3.0, p.track)
        } else if v < 0 {
            (16.0, p.warn)
        } else {
            ((5.0 + (v as f32) * 3.0).min(18.0), p.accent)
        };
        div()
            .w(px(3.5))
            .h(px(h_px))
            .rounded(px(1.))
            .bg(c(col))
    }))
}

/// 区块标题头（对齐 `SectionHead`：16px 半粗 + 淡灰计数）。
pub fn section_head(title: &str, count: Option<String>, p: CfPalette) -> Div {
    div()
        .h_flex()
        .items_baseline()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(16.))
                .font_semibold()
                .text_color(c(p.ink))
                .child(title.to_owned()),
        )
        .when_some(count, |d, cnt| {
            d.child(
                div()
                    .text_size(px(12.))
                    .text_color(c(p.ink_muted))
                    .child(cnt),
            )
        })
}

/// 纯黑白高对比主操作按钮内部样式（Dark: `#F4F4F5` / `#09090B`，Light: `#111113` / `#FFFFFF`）。
pub fn btn_mono(
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    p: CfPalette,
) -> Div {
    div()
        .h(px(32.))
        .px(px(13.))
        .rounded(px(6.))
        .bg(c(p.cta_bg))
        .h_flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .text_size(px(13.))
        .font_semibold()
        .text_color(c(p.cta_fg))
        .when_some(icon, |d, ic| d.child(lucide_icon(ic, 13.0, p.cta_fg)))
        .child(label.into())
}

/// 翡翠绿运行主操作按钮内部样式（仅用于「立即运行 / 试跑本步」）。
pub fn btn_run(
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    p: CfPalette,
) -> Div {
    div()
        .h(px(32.))
        .px(px(14.))
        .rounded(px(6.))
        .bg(c(p.run_bg))
        .h_flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .text_size(px(13.))
        .font_semibold()
        .text_color(c(p.run_fg))
        .when_some(icon, |d, ic| d.child(lucide_icon(ic, 12.5, p.run_fg)))
        .child(label.into())
}

/// 克制线框次级按钮内部样式。
pub fn btn_outline(
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    p: CfPalette,
) -> Div {
    div()
        .h(px(32.))
        .px(px(12.))
        .rounded(px(6.))
        .bg(c(p.surface))
        .border_1()
        .border_color(c(p.border))
        .h_flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .text_size(px(12.5))
        .font_medium()
        .text_color(c(p.ink))
        .when_some(icon, |d, ic| d.child(lucide_icon(ic, 13.0, p.ink_secondary)))
        .child(label.into())
}

/// 无框幽灵按钮内部样式（对齐 Figma `GhostButton` / `Btn variant="ghost"`）。
pub fn btn_ghost(
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    active: bool,
    p: CfPalette,
) -> Div {
    div()
        .h(px(28.))
        .px(px(9.))
        .rounded(px(6.))
        .when(active, |d| d.bg(c(p.surface_soft)))
        .h_flex()
        .items_center()
        .justify_center()
        .gap(px(5.))
        .text_size(px(12.5))
        .font_medium()
        .text_color(c(if active { p.ink } else { p.ink_secondary }))
        .when_some(icon, |d, ic| {
            d.child(lucide_icon(
                ic,
                13.5,
                if active { p.ink } else { p.ink_secondary },
            ))
        })
        .child(label.into())
}

/// 表单字段标签（11px ink3，对齐 Figma `Label`）。
pub fn field_label(text: impl Into<SharedString>, p: CfPalette) -> Div {
    div()
        .text_size(px(11.))
        .font_medium()
        .text_color(c(p.ink_muted))
        .child(text.into())
}

/// 静默单色键盘徽标（对齐 Figma `Kbd`）。
pub fn kbd_chip(text: impl Into<SharedString>, p: CfPalette) -> Div {
    div()
        .px(px(6.))
        .py(px(1.5))
        .rounded(px(4.))
        .bg(c(p.recess))
        .border_1()
        .border_color(c(p.border))
        .text_size(px(10.5))
        .text_color(c(p.ink_muted))
        .child(text.into())
}
