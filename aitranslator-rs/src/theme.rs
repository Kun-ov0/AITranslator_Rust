//! 设计令牌：颜色、字号、圆角、间距、动效时长。
//!
//! 全仓库只有这个文件允许出现颜色字面量；其他文件一律通过 `tokens(cx)` / `ActiveTheme` 取色，
//! 通过本文件的常量取尺寸与字号。

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{App, Global, Hsla, SharedString, px};

// ───────────────────────────── 颜色工具 ─────────────────────────────

fn hex(v: u32) -> Hsla {
    gpui_kit::rgb(v).into()
}

fn hexa(v: u32, alpha: f32) -> Hsla {
    let c: Hsla = gpui_kit::rgb(v).into();
    c.opacity(alpha)
}

// ───────────────────────────── 调色板 ─────────────────────────────

/// 语义化调色板（暗色为唯一交付主题；亮色按同一语义给值，保证组件在亮色下也不崩）。
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Hsla,
    pub chrome: Hsla,
    pub surface: Hsla,
    pub surface_hover: Hsla,
    pub raised: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_disabled: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_soft: Hsla,
    pub on_accent: Hsla,
    pub danger: Hsla,
    pub danger_hover: Hsla,
    pub warning: Hsla,
    pub success: Hsla,
    pub focus: Hsla,
    pub track: Hsla,
    pub scrim: Hsla,
    /// 图标按钮 hover 的浅底（8% 白 / 亮色下 6% 黑）。
    pub overlay_hover: Hsla,
    pub overlay_active: Hsla,
    pub shadow: Hsla,
}

pub fn dark_palette() -> Palette {
    Palette {
        bg: hex(0x141821),
        chrome: hex(0x0F131A),
        surface: hex(0x1A202C),
        surface_hover: hex(0x202838),
        raised: hex(0x232C3C),
        border: hex(0x2A3444),
        border_strong: hex(0x3B4860),
        text: hex(0xE7ECF3),
        text_muted: hex(0x9AA7BA),
        text_disabled: hex(0x5D6A7E),
        accent: hex(0x7283F5),
        accent_hover: hex(0x8695F8),
        accent_soft: hexa(0x7283F5, 0.16),
        on_accent: hex(0xFFFFFF),
        danger: hex(0xF06A72),
        danger_hover: hex(0xF58288),
        warning: hex(0xE5A84A),
        success: hex(0x4FC08D),
        focus: hex(0x9AA8FF),
        track: hex(0x283244),
        scrim: hexa(0x000000, 0.66),
        overlay_hover: hexa(0xFFFFFF, 0.08),
        overlay_active: hexa(0xFFFFFF, 0.12),
        shadow: hexa(0x000000, 0.5),
    }
}

pub fn light_palette() -> Palette {
    Palette {
        bg: hex(0xF5F6F8),
        chrome: hex(0xECEFF3),
        surface: hex(0xFFFFFF),
        surface_hover: hex(0xF1F3F7),
        raised: hex(0xFFFFFF),
        border: hex(0xDDE2EA),
        border_strong: hex(0xC3CAD6),
        text: hex(0x1C2430),
        text_muted: hex(0x5B6779),
        text_disabled: hex(0x9AA5B4),
        accent: hex(0x4F5FD8),
        accent_hover: hex(0x6473E3),
        accent_soft: hexa(0x4F5FD8, 0.12),
        on_accent: hex(0xFFFFFF),
        danger: hex(0xD1495B),
        danger_hover: hex(0xDE5F70),
        warning: hex(0xB7791F),
        success: hex(0x2F9E6E),
        focus: hex(0x7283F5),
        track: hex(0xE2E7EF),
        scrim: hexa(0x000000, 0.45),
        overlay_hover: hexa(0x000000, 0.06),
        overlay_active: hexa(0x000000, 0.1),
        shadow: hexa(0x000000, 0.18),
    }
}

/// 全局生效的令牌（颜色以外的语义槽也放这里，方便组件读取）。
#[derive(Clone, Debug)]
pub struct Tokens {
    pub colors: Palette,
    pub ui_font: SharedString,
    pub mono_font: SharedString,
    pub dark: bool,
}

impl Global for Tokens {}

/// 当前主题令牌。未初始化时回退到暗色。
pub fn tokens(cx: &App) -> Tokens {
    cx.try_global::<Tokens>()
        .cloned()
        .unwrap_or_else(|| Tokens {
            colors: dark_palette(),
            ui_font: ui_font_name().into(),
            mono_font: mono_font_name().into(),
            dark: true,
        })
}

pub fn ui_font_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Microsoft YaHei UI"
    }
    #[cfg(target_os = "macos")]
    {
        "PingFang SC"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "Noto Sans CJK SC"
    }
}

pub fn mono_font_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Cascadia Mono"
    }
    #[cfg(target_os = "macos")]
    {
        "SF Mono"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "DejaVu Sans Mono"
    }
}

// ───────────────────────────── 布局常量（唯一来源：UI.md §3） ─────────────────────────────

pub const WIN_W: f32 = 400.0;
pub const WIN_H: f32 = 600.0;
pub const TITLEBAR_H: f32 = 30.0;
pub const RAIL_W: f32 = 50.0;
pub const HEADER_H: f32 = 48.0;
pub const MODEL_BAR_H: f32 = 24.0;
pub const CONTENT_PAD: f32 = 6.0;
pub const CARD_W: f32 = 340.0;
pub const CARD_H: f32 = 52.0;
pub const CARD_GAP: f32 = 4.0;
pub const LIST_VIEW_H: f32 = WIN_H - TITLEBAR_H - HEADER_H - MODEL_BAR_H;
pub const LOG_LINE_H: f32 = 18.0;
pub const LIST_INSET_X: f32 = 5.0;
pub const LOG_PAD_X: f32 = 10.0;
pub const CARD_PAD_X: f32 = 10.0;
pub const CARD_PAD_Y: f32 = 8.0;
pub const DIALOG_W_SM: f32 = 280.0;
pub const DIALOG_W_MD: f32 = 320.0;
pub const DIALOG_W_LG: f32 = 400.0;
/// 区块头 / 对话框按钮高度
pub const BUTTON_H: f32 = 32.0;
pub const ICON_BTN_HEADER: f32 = 32.0;
pub const ICON_BTN_CARD: f32 = 24.0;
pub const ICON_BTN_SM: f32 = 20.0;
pub const TEXT_BTN_W: f32 = 64.0;
pub const MODEL_BAR_ICON: f32 = 12.0;
pub const PROGRESS_H: f32 = 3.0;
pub const HAIRLINE: f32 = 1.0;

// ───────────────────────────── 字号阶梯（只有五档） ─────────────────────────────

pub const FS_11: f32 = 11.0;
pub const FS_12: f32 = 12.0;
pub const FS_13: f32 = 13.0;
pub const FS_14: f32 = 14.0;
pub const FS_15: f32 = 15.0;

// ───────────────────────────── 圆角（只有三档） ─────────────────────────────

pub const R_4: f32 = 4.0;
pub const R_6: f32 = 6.0;
pub const R_8: f32 = 8.0;

// ───────────────────────────── 间距（只取 2/4/6/8/12/16/24） ─────────────────────────────

pub const SP_2: f32 = 2.0;
pub const SP_4: f32 = 4.0;
pub const SP_6: f32 = 6.0;
pub const SP_8: f32 = 8.0;
pub const SP_12: f32 = 12.0;
pub const SP_16: f32 = 16.0;
pub const SP_24: f32 = 24.0;

// ───────────────────────────── 动效时长（毫秒） ─────────────────────────────

pub const DUR_HOVER_MS: u64 = 100;
pub const DUR_PANEL_MS: u64 = 160;
pub const DUR_WINDOW_MS: u64 = 200;

// ───────────────────────────── 应用主题 ─────────────────────────────

/// 在 `gpui_kit::init(cx)` 之后调用：把暗色令牌写入 gpui-kit 的主题语义槽。
pub fn apply(cx: &mut App) {
    // 暗色主题关闭 ClearType 子像素渲染，改用灰度抗锯齿，避免 125%/150% 缩放出现彩边和锯齿。
    cx.set_text_rendering_mode(gpui_kit::TextRenderingMode::Grayscale);
    let palette = dark_palette();
    cx.set_global(Tokens {
        colors: palette,
        ui_font: ui_font_name().into(),
        mono_font: mono_font_name().into(),
        dark: true,
    });

    // 先切到暗色模式（会按内置配置重置颜色），再逐槽覆盖。
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = ui_font_name().into();
        theme.mono_font_family = mono_font_name().into();
        theme.font_size = px(FS_12);
        theme.mono_font_size = px(FS_12);
        theme.radius = px(R_6);
        theme.radius_lg = px(R_8);
        theme.window_radius = px(0.0);
        theme.shadow = true;

        let c = &mut theme.colors;
        c.background = palette.bg;
        c.foreground = palette.text;
        c.border = palette.border;
        c.input = palette.surface;
        c.primary = palette.accent;
        c.primary_hover = palette.accent_hover;
        c.primary_active = palette.accent;
        c.primary_foreground = palette.on_accent;
        c.accent = palette.accent_soft;
        c.accent_foreground = palette.accent;
        c.danger = palette.danger;
        c.danger_hover = palette.danger_hover;
        c.danger_active = palette.danger;
        c.danger_foreground = palette.on_accent;
        c.warning = palette.warning;
        c.warning_foreground = palette.on_accent;
        c.success = palette.success;
        c.success_foreground = palette.on_accent;
        c.muted = palette.surface;
        c.muted_foreground = palette.text_muted;
        c.secondary = palette.surface;
        c.secondary_hover = palette.surface_hover;
        c.secondary_active = palette.raised;
        c.secondary_foreground = palette.text;

        c.button = palette.surface;
        c.button_hover = palette.surface_hover;
        c.button_active = palette.raised;
        c.button_foreground = palette.text;
        c.button_primary = palette.accent;
        c.button_primary_hover = palette.accent_hover;
        c.button_primary_active = palette.accent;
        c.button_primary_foreground = palette.on_accent;
        c.button_secondary = palette.surface;
        c.button_secondary_hover = palette.surface_hover;
        c.button_secondary_active = palette.raised;
        c.button_secondary_foreground = palette.text;
        c.button_danger = palette.danger;
        c.button_danger_hover = palette.danger_hover;
        c.button_danger_active = palette.danger;
        c.button_danger_foreground = palette.on_accent;

        c.group_box = palette.surface;
        c.group_box_foreground = palette.text;
        c.popover = palette.raised;
        c.popover_foreground = palette.text;
        c.sidebar = palette.chrome;
        c.sidebar_foreground = palette.text_muted;
        c.sidebar_accent = palette.accent_soft;
        c.sidebar_accent_foreground = palette.accent;
        c.sidebar_border = palette.border;
        c.title_bar = palette.chrome;
        c.title_bar_border = palette.border;
        c.ring = palette.focus;
        c.caret = palette.text;
        c.overlay = palette.scrim;
        c.selection = palette.accent_soft;
        c.link = palette.accent;
        c.link_hover = palette.accent_hover;
        c.progress_bar = palette.accent;
        c.slider_bar = palette.track;
        c.slider_thumb = palette.accent;
        c.switch = palette.track;
        c.switch_thumb = palette.text;
        c.scrollbar = palette.bg;
        c.scrollbar_thumb = palette.border;
        c.scrollbar_thumb_hover = palette.border_strong;
        c.list = palette.bg;
        c.list_hover = palette.surface_hover;
        c.list_active = palette.accent_soft;
        c.list_active_border = palette.accent;
        c.list_even = palette.bg;
        c.list_head = palette.surface;
        c.tab_bar = palette.chrome;
        c.tab = palette.surface;
        c.tab_active = palette.surface;
        c.tab_foreground = palette.text_muted;
        c.tab_active_foreground = palette.text;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_constants_match_spec() {
        assert_eq!((WIN_W, WIN_H), (400.0, 600.0));
        assert_eq!(
            (TITLEBAR_H, RAIL_W, HEADER_H, MODEL_BAR_H),
            (30.0, 50.0, 48.0, 24.0)
        );
        assert_eq!(
            (CARD_W, CARD_H, CARD_GAP, CONTENT_PAD),
            (340.0, 52.0, 4.0, 6.0)
        );
        assert_eq!(
            (CARD_W + 2.0 * CONTENT_PAD, CARD_W + 2.0 * CONTENT_PAD),
            (352.0, 352.0)
        );
    }
}
