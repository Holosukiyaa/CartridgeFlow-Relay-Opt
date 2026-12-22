//! CartridgeFlow 设计系统主题令牌（1:1 映射 Figma Make `运行台.zip` / `设计台.zip` Obsidian & Alabaster 色板）。
//! 默认深邃曜黑，支持一键切换纯净浅白 / 暖纸浅色；严禁绘制 macOS 左上角三点。

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, px, rgb};
use serde::{Deserialize, Serialize};

pub const SANS_FONT: &str = "Microsoft YaHei UI";
pub const MONO_FONT: &str = "Cascadia Mono";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CfThemeVariant {
    Warm,
    Pure,
    #[default]
    Dark,
}

impl CfThemeVariant {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "深邃曜黑",
            Self::Pure => "纯净浅白",
            Self::Warm => "暖纸浅色",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "warm" => Self::Warm,
            "pure" => Self::Pure,
            _ => Self::Dark,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Warm => "warm",
            Self::Pure => "pure",
            Self::Dark => "dark",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub fn toggled(self) -> Self {
        if self.is_dark() {
            Self::Pure
        } else {
            Self::Dark
        }
    }
}

/// CartridgeFlow 精确视觉 Token（来自用户定稿 Figma Make `src/index.css`）。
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
    pub cta_bg: u32,
    pub cta_fg: u32,
    pub run_bg: u32,
    pub run_fg: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_soft: u32,
    pub accent_border: u32,
    pub lav: u32,
    pub track: u32,
    pub vault_bg: u32,
    pub slot_bg: u32,
    pub line_soft: u32,
    pub violet: u32,
    pub edge: u32,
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
    // 柔光暖纸浅色（低饱和中性暖灰底 #F3F3F1 + 纯白浮卡 #FFFFFF + 柔和细线 #E2E2DE + 克制翡翠绿）
    page: 0xF3F3F1,
    rail: 0xFAFAFA,
    surface: 0xFFFFFF,
    surface_soft: 0xF7F7F5,
    recess: 0xEAEAE6,
    border: 0xE2E2DD,
    border_strong: 0xC8C8C1,
    ink: 0x111215,
    ink_secondary: 0x52555E,
    ink_muted: 0x858994,
    cta_bg: 0x16171B,
    cta_fg: 0xFFFFFF,
    run_bg: 0x10A37F,
    run_fg: 0xFFFFFF,
    accent: 0x10A37F,
    accent_hover: 0x0D8A6B,
    accent_soft: 0xECFDF7,
    accent_border: 0xB8EEDB,
    lav: 0x5E6AD2,
    track: 0xE4E4E0,
    vault_bg: 0xFBFBFA,
    slot_bg: 0xF4F4F2,
    line_soft: 0xECECE8,
    violet: 0x6E6AD8,
    edge: 0xC4C6CE,
    ok: 0x10A37F,
    ok_soft: 0xECFDF7,
    ok_border: 0xB8EEDB,
    warn: 0xD97706,
    warn_soft: 0xFFFBEB,
    warn_border: 0xFDE68A,
    err: 0xDC2626,
    err_soft: 0xFEF2F2,
    err_border: 0xFECACA,
    info: 0x2563EB,
    info_soft: 0xEFF6FF,
    gallery_frame: 0xF3F3F1,
    canvas_dot: 0xD6D6D0,
    docs_vault_bg: 0xFBFBFA,
    toast_bg: 0x16171B,
    toast_fg: 0xFFFFFF,
};

pub const PURE_MINIMAL_LIGHT: CfPalette = CfPalette {
    // Linear / Vercel 纯净画室浅色（纯中性灰白画布 #F5F6F8 + 纯白立体浮卡 #FFFFFF + 极细灰线 #E3E5EA + 单一克制翡翠绿）
    page: 0xF5F6F8,
    rail: 0xFAFAFB,
    surface: 0xFFFFFF,
    surface_soft: 0xF8F9FB,
    recess: 0xECEEF2,
    border: 0xE2E4E9,
    border_strong: 0xC6CAD3,
    ink: 0x111318,
    ink_secondary: 0x525763,
    ink_muted: 0x868B96,
    cta_bg: 0x16181D,
    cta_fg: 0xFFFFFF,
    run_bg: 0x10A37F,
    run_fg: 0xFFFFFF,
    accent: 0x10A37F,
    accent_hover: 0x0D8A6B,
    accent_soft: 0xECFDF7,
    accent_border: 0xB8EEDB,
    lav: 0x5E6AD2,
    track: 0xE4E6EC,
    vault_bg: 0xFBFBFC,
    slot_bg: 0xF3F4F7,
    line_soft: 0xECEEF2,
    violet: 0x6E6AD8,
    edge: 0xC2C6D0,
    ok: 0x10A37F,
    ok_soft: 0xECFDF7,
    ok_border: 0xB8EEDB,
    warn: 0xD97706,
    warn_soft: 0xFFFBEB,
    warn_border: 0xFDE68A,
    err: 0xDC2626,
    err_soft: 0xFEF2F2,
    err_border: 0xFECACA,
    info: 0x2563EB,
    info_soft: 0xEFF6FF,
    gallery_frame: 0xF5F6F8,
    canvas_dot: 0xD3D6DF,
    docs_vault_bg: 0xFBFBFC,
    toast_bg: 0x16181D,
    toast_fg: 0xFFFFFF,
};

pub const DEEP_NIGHT_DARK: CfPalette = CfPalette {
    // 对标 Linear / Vercel Geist / Figma UI3 工业标准深色（纯中性石墨黑阶，彻底杜绝发绿发青脏灰 + 90/8/2 极度克制强调色）
    // Level 0 Canvas #0B0C0E -> Level 1 Chrome #111215 -> Level 2 Card #191A1F -> Level 3 Focus #212329
    rail: 0x111215,
    page: 0x0B0C0E,
    surface: 0x191A1F,
    surface_soft: 0x212329,
    recess: 0x121317,
    border: 0x25272E,
    border_strong: 0x32353F,
    ink: 0xF1F2F4,
    ink_secondary: 0xA6ABB5,
    ink_muted: 0x6E737F,
    cta_bg: 0xEFEFF1,
    cta_fg: 0x0B0C0E,
    run_bg: 0x2BB68E,
    run_fg: 0x061712,
    accent: 0x38C69C,
    accent_hover: 0x28A680,
    accent_soft: 0x13241F,
    accent_border: 0x22483E,
    lav: 0x7C84F3,
    track: 0x23252C,
    vault_bg: 0x141519,
    slot_bg: 0x121317,
    line_soft: 0x22242B,
    violet: 0x8A84F5,
    edge: 0x333640,
    ok: 0x38C69C,
    ok_soft: 0x13241F,
    ok_border: 0x22483E,
    warn: 0xE2A73B,
    warn_soft: 0x261F12,
    warn_border: 0x4A3A1E,
    err: 0xE55B65,
    err_soft: 0x291518,
    err_border: 0x4E242B,
    info: 0x5B9CF6,
    info_soft: 0x131F30,
    gallery_frame: 0x08090B,
    canvas_dot: 0x1E2026,
    docs_vault_bg: 0x141519,
    toast_bg: 0x1D1F25,
    toast_fg: 0xF1F2F4,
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
    theme.font_family = SANS_FONT.into();
    theme.mono_font_family = MONO_FONT.into();
    theme.font_size = px(13.);
    theme.mono_font_size = px(12.);
    theme.focus_ring = false;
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
    theme.colors.primary = c(p.cta_bg);
    theme.colors.primary_hover = c(p.cta_bg);
    theme.colors.primary_active = c(p.cta_bg);
    theme.colors.primary_foreground = c(p.cta_fg);
    theme.colors.button_primary = c(p.cta_bg);
    theme.colors.button_primary_hover = c(p.cta_bg);
    theme.colors.button_primary_active = c(p.cta_bg);
    theme.colors.button_primary_foreground = c(p.cta_fg);
    theme.colors.button_danger = c(p.err);
    theme.colors.button_danger_hover = c(p.err);
    theme.colors.button_danger_foreground = c(0xFFFFFF);
    theme.colors.accent = c(p.surface_soft);
    theme.colors.accent_foreground = c(p.ink);
    theme.colors.ring = c(p.lav);
    theme.colors.success = c(p.ok);
    theme.colors.warning = c(p.warn);
    theme.colors.danger = c(p.err);
    theme.colors.info = c(p.info);
    theme.colors.link = c(p.accent);
    theme.colors.link_hover = c(p.accent_hover);
    theme.colors.table_head = c(p.rail);
    theme.colors.table_head_foreground = c(p.ink);
    theme.tokens = gpui_kit::component::theme::ThemeTokens::from(&theme.colors);
}
