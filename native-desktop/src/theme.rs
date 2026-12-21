//! CartridgeFlow 浅色精密机械工作台主题体系（严格锁定设计圣经 Hex 色阶，支持 暖纸/纯白/夜间 三档切换）。
//! 严守双端原生红线：默认浅色暖纸优先，绝不绘制任何 macOS 左上角三点。

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, rgb};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CfThemeVariant {
    #[default]
    Warm,
    Pure,
    Dark,
}

impl CfThemeVariant {
    pub fn label(self) -> &'static str {
        match self {
            Self::Warm => "暖纸编辑风",
            Self::Pure => "纯白极简",
            Self::Dark => "深邃夜间",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "pure" => Self::Pure,
            "dark" => Self::Dark,
            _ => Self::Warm,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Warm => "warm",
            Self::Pure => "pure",
            Self::Dark => "dark",
        }
    }
}

/// CartridgeFlow 精确视觉 Token（来自 Design Bible v1.0 & 现版 common.css / author.css 实测值）。
#[derive(Debug, Clone, Copy)]
pub struct CfPalette {
    pub page: u32,
    pub rail: u32,
    pub surface: u32,
    pub surface_soft: u32,
    pub recess: u32,
    pub border: u32,
    pub border_strong: u32,
    pub ink: u32,
    pub ink_secondary: u32,
    pub ink_muted: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_soft: u32,
    pub accent_border: u32,
    pub ok: u32,
    pub ok_soft: u32,
    pub ok_border: u32,
    pub warn: u32,
    pub warn_soft: u32,
    pub warn_border: u32,
    pub err: u32,
    pub err_soft: u32,
    pub err_border: u32,
    pub info: u32,
    pub info_soft: u32,
    pub gallery_frame: u32,
    pub canvas_dot: u32,
    pub docs_vault_bg: u32,
    pub toast_bg: u32,
    pub toast_fg: u32,
}

pub const WARM_PRECISION_LIGHT: CfPalette = CfPalette {
    // 1:1 严格还原 GitHub origin/main desktop/ui/common.css & author.css 原版暖纸工作站色板
    page: 0xF9F9F7,
    rail: 0xF5F5F3,
    surface: 0xFFFFFF,
    surface_soft: 0xFAF9FD,
    recess: 0xF2F1F6,
    border: 0xE7E7EC,
    border_strong: 0xD5D3E2,
    ink: 0x24252D,
    ink_secondary: 0x4E505E,
    ink_muted: 0x767684,
    accent: 0x5752CE,
    accent_hover: 0x4641B5,
    accent_soft: 0xEEEDFC,
    accent_border: 0xD5D2FB,
    ok: 0x2F7758,
    ok_soft: 0xEDF6F1,
    ok_border: 0xC5DFD1,
    warn: 0x8D631C,
    warn_soft: 0xFBF5E8,
    warn_border: 0xE7C574,
    err: 0xB83B56,
    err_soft: 0xFDF0F3,
    err_border: 0xEFC6D0,
    info: 0x2262A8,
    info_soft: 0xEDF4FC,
    gallery_frame: 0x14151C,
    canvas_dot: 0xD8D6E2,
    docs_vault_bg: 0xF5F4FD,
    toast_bg: 0x24252D,
    toast_fg: 0xFFFFFF,
};

pub const PURE_MINIMAL_LIGHT: CfPalette = CfPalette {
    page: 0xF7F8FA,
    rail: 0xFCFCFD,
    surface: 0xFFFFFF,
    surface_soft: 0xF6F7FB,
    recess: 0xEFF1F7,
    border: 0xE6E8EF,
    border_strong: 0xD5D3E2,
    ..WARM_PRECISION_LIGHT
};

pub const DEEP_NIGHT_DARK: CfPalette = CfPalette {
    page: 0x181920,
    rail: 0x1E2028,
    surface: 0x232530,
    surface_soft: 0x2A2D3A,
    recess: 0x20222C,
    border: 0x323546,
    border_strong: 0x43475D,
    ink: 0xEFEFF5,
    ink_secondary: 0xC5C6D4,
    ink_muted: 0x8E90A4,
    accent: 0x7B76EF,
    accent_hover: 0x6A64E6,
    accent_soft: 0x2E2C52,
    accent_border: 0x474382,
    ok: 0x5CC494,
    ok_soft: 0x1D352C,
    ok_border: 0x2C5545,
    warn: 0xEAB55A,
    warn_soft: 0x362C1C,
    warn_border: 0x5C4928,
    err: 0xF07B93,
    err_soft: 0x3B2029,
    err_border: 0x633343,
    info: 0x6BB0F5,
    info_soft: 0x1D2C3F,
    gallery_frame: 0x0F1016,
    canvas_dot: 0x34374A,
    docs_vault_bg: 0x282742,
    toast_bg: 0x383B4E,
    toast_fg: 0xF4F5FA,
};

pub fn palette(variant: CfThemeVariant) -> CfPalette {
    match variant {
        CfThemeVariant::Warm => WARM_PRECISION_LIGHT,
        CfThemeVariant::Pure => PURE_MINIMAL_LIGHT,
        CfThemeVariant::Dark => DEEP_NIGHT_DARK,
    }
}

#[inline]
pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// 将 CartridgeFlow 主题同步应用到 gpui-component 全局 Theme，确保全部内置控件与暖纸精密色阶无缝融合。
pub fn apply_cf_theme(variant: CfThemeVariant, cx: &mut App) {
    let mode = match variant {
        CfThemeVariant::Dark => ThemeMode::Dark,
        CfThemeVariant::Warm | CfThemeVariant::Pure => ThemeMode::Light,
    };
    Theme::change(mode, None, cx);
    let p = palette(variant);
    let theme = Theme::global_mut(cx);
    theme.colors.background = c(p.page);
    theme.colors.foreground = c(p.ink);
    theme.colors.sidebar = c(p.rail);
    theme.colors.sidebar_foreground = c(p.ink);
    theme.colors.sidebar_border = c(p.border);
    theme.colors.popover = c(p.surface);
    theme.colors.popover_foreground = c(p.ink);
    theme.colors.secondary = c(p.recess);
    theme.colors.secondary_hover = c(p.surface_soft);
    theme.colors.secondary_foreground = c(p.ink_secondary);
    theme.colors.muted = c(p.recess);
    theme.colors.muted_foreground = c(p.ink_muted);
    theme.colors.border = c(p.border);
    theme.colors.input = c(p.border_strong);
    theme.colors.primary = c(p.accent);
    theme.colors.primary_hover = c(p.accent_hover);
    theme.colors.primary_active = c(p.accent_hover);
    theme.colors.primary_foreground = c(0xFFFFFF);
    theme.colors.button_primary = c(p.accent);
    theme.colors.button_primary_hover = c(p.accent_hover);
    theme.colors.button_primary_active = c(p.accent_hover);
    theme.colors.button_primary_foreground = c(0xFFFFFF);
    theme.colors.button_danger = c(p.err);
    theme.colors.button_danger_hover = c(p.err);
    theme.colors.button_danger_foreground = c(0xFFFFFF);
    theme.colors.accent = c(p.accent_soft);
    theme.colors.accent_foreground = c(p.accent);
    theme.colors.ring = c(p.accent_border);
    theme.colors.success = c(p.ok);
    theme.colors.warning = c(p.warn);
    theme.colors.danger = c(p.err);
    theme.colors.info = c(p.info);
    theme.colors.link = c(p.accent);
    theme.colors.link_hover = c(p.accent_hover);
    theme.colors.table_head = c(p.rail);
    theme.colors.table_head_foreground = c(p.ink);
    // 同步刷新 gpui-component 1.0 的 semantic ThemeTokens，确保 Button::primary() 等内置组件精确使用 #5752CE 靛蓝
    theme.tokens = gpui_kit::component::theme::ThemeTokens::from(&theme.colors);
}
