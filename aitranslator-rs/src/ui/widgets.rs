//! 最小视觉原语：图标按钮、文字按钮、区块、提示等。
//!
//! 所有颜色都来自 `theme::Palette`，尺寸来自 `theme` 常量。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, AnyView, ClickEvent, IntoElement, SharedString, Window, div, px};

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable};

use crate::theme::*;

// ───────────────────────────── 图标 ─────────────────────────────

/// 不显式设色，继承父容器文字颜色（hover 时随父级一起变化）。
pub fn ico(icon: IconName, size: f32) -> impl IntoElement {
    Icon::new(icon).with_size(px(size))
}

pub fn tip(text: impl Into<SharedString>) -> AnyElement {
    let text: SharedString = text.into();
    // 占位：实际 tooltip 由按钮的 .tooltip 提供；这个函数只用于静态包裹时无需使用。
    div().child(text).into_any_element()
}

fn make_tooltip(text: SharedString, window: &mut Window, cx: &mut gpui_kit::App) -> AnyView {
    Tooltip::new(text).build(window, cx)
}

// ───────────────────────────── 图标按钮 ─────────────────────────────

/// 纯图标按钮：默认 text_muted，hover 变 text + 8% 浅底，disabled 不可点。
/// `destructive` 时 hover 背景用 danger（标题栏关闭按钮）。
#[allow(clippy::too_many_arguments)]
pub fn icon_btn(
    pal: &Palette,
    id: &'static str,
    icon: IconName,
    hit: f32,
    icon_px: f32,
    tip: Option<&'static str>,
    disabled: bool,
    destructive: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    let color = if disabled {
        pal.text_disabled
    } else {
        pal.text_muted
    };
    let mut d = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(hit))
        .rounded(px(R_4))
        .text_color(color)
        .child(ico(icon, icon_px));
    if !disabled {
        let hover_bg = if destructive {
            pal.danger
        } else {
            pal.overlay_hover
        };
        let hover_fg = if destructive { pal.on_accent } else { pal.text };
        let pal_c = *pal;
        d = d
            .cursor_pointer()
            .hover(move |st| st.bg(hover_bg).text_color(hover_fg))
            .active(move |st| {
                if destructive {
                    st.bg(pal_c.danger_hover)
                } else {
                    st.bg(pal_c.overlay_active)
                }
            })
            .on_click(on_click);
    }
    if let Some(text) = tip {
        let text: SharedString = text.into();
        d = d.tooltip(move |window, cx| make_tooltip(text.clone(), window, cx));
    }
    d.into_any_element()
}

// ───────────────────────────── 文字按钮 ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Ghost,
    Outline,
    Primary,
    Danger,
}

/// 文字 / 图标+文字按钮。固定尺寸由调用方给出（64×32、120×32 等）。
#[allow(clippy::too_many_arguments)]
pub fn text_btn(
    pal: &Palette,
    id: &'static str,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    w: f32,
    h: f32,
    kind: BtnKind,
    disabled: bool,
    selected: bool,
    tip: Option<&'static str>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    let pal_c = *pal;
    let (bg, fg, border) = if disabled {
        match kind {
            BtnKind::Primary => (pal.track, pal.text_disabled, None),
            _ => (
                gpui_kit::transparent_black(),
                pal.text_disabled,
                Some(pal.border),
            ),
        }
    } else {
        match kind {
            BtnKind::Ghost => {
                if selected {
                    (pal.overlay_active, pal.text, None)
                } else {
                    (gpui_kit::transparent_black(), pal.text_muted, None)
                }
            }
            BtnKind::Outline => (gpui_kit::transparent_black(), pal.text, Some(pal.border)),
            BtnKind::Primary => (pal.accent, pal.on_accent, None),
            BtnKind::Danger => (pal.danger, pal.on_accent, None),
        }
    };

    let mut d = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(SP_6))
        .h(px(h))
        .w(px(w))
        .px(px(SP_8))
        .rounded(px(R_6))
        .bg(bg)
        .text_color(fg)
        .text_size(px(FS_13))
        .font_weight(gpui_kit::FontWeight::MEDIUM);
    if let Some(ic) = icon {
        d = d.child(ico(ic, ACTION_ICON));
    }
    d = d.child(label.into());
    if let Some(b) = border {
        d = d.border_1().border_color(b);
    }
    if !disabled {
        let hover = |st: gpui_kit::StyleRefinement| match kind {
            BtnKind::Ghost => st.bg(pal_c.overlay_hover).text_color(pal_c.text),
            BtnKind::Outline => st
                .bg(pal_c.overlay_hover)
                .border_color(pal_c.border_strong)
                .text_color(pal_c.text),
            BtnKind::Primary => st.bg(pal_c.accent_hover),
            BtnKind::Danger => st.bg(pal_c.danger_hover),
        };
        let active = |st: gpui_kit::StyleRefinement| match kind {
            BtnKind::Ghost => st.bg(pal_c.overlay_active),
            BtnKind::Outline => st.bg(pal_c.overlay_active),
            BtnKind::Primary => st.bg(pal_c.accent),
            BtnKind::Danger => st.bg(pal_c.danger),
        };
        d = d
            .cursor_pointer()
            .hover(hover)
            .active(active)
            .on_click(on_click);
    }
    if let Some(text) = tip {
        let text: SharedString = text.into();
        d = d.tooltip(move |window, cx| make_tooltip(text.clone(), window, cx));
    }
    d.into_any_element()
}

/// 仅图标 + 文字的小号按钮（设置/模板头部 64×32 的通用形态）。
#[allow(clippy::too_many_arguments)]
pub fn head_btn(
    pal: &Palette,
    id: &'static str,
    label: impl Into<SharedString>,
    icon: IconName,
    kind: BtnKind,
    disabled: bool,
    tip: Option<&'static str>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    text_btn(
        pal,
        id,
        label,
        Some(icon),
        TEXT_BTN_W,
        HEADER_BTN_H,
        kind,
        disabled,
        false,
        tip,
        on_click,
    )
}

/// 竖版表单字段：标签在上、可选说明在中、控件占满整行。
pub fn field_stack(
    pal: &Palette,
    label: impl Into<SharedString>,
    desc: Option<&'static str>,
    control: impl IntoElement,
) -> AnyElement {
    let mut col = div()
        .flex()
        .flex_col()
        .gap(px(SP_4))
        .w_full()
        .child(
            div()
                .text_size(px(FS_12))
                .text_color(pal.text)
                .whitespace_normal()
                .child(label.into()),
        );
    if let Some(d) = desc {
        col = col.child(
            div()
                .text_size(px(FS_11))
                .text_color(pal.text_muted)
                .whitespace_normal()
                .child(d),
        );
    }
    col.child(div().w_full().child(control)).into_any_element()
}

/// 数值字段：标签 + 输入框同一行，说明在下方可换行。
pub fn numeric_field(
    pal: &Palette,
    label: impl Into<SharedString>,
    desc: &'static str,
    input: impl IntoElement,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(SP_4))
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SP_8))
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .text_size(px(FS_12))
                        .text_color(pal.text)
                        .whitespace_normal()
                        .child(label.into()),
                )
                .child(div().flex_none().child(input)),
        )
        .child(
            div()
                .text_size(px(FS_11))
                .text_color(pal.text_muted)
                .whitespace_normal()
                .child(desc),
        )
        .into_any_element()
}

/// 可换行的分段选择按钮（接口类型等）。
pub fn choice_btn(
    pal: &Palette,
    id: &'static str,
    label: &'static str,
    selected: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    let pal_c = *pal;
    let (bg, fg, border) = if disabled {
        (gpui_kit::transparent_black(), pal.text_disabled, pal.border)
    } else if selected {
        (pal.accent_soft, pal.accent, pal.accent)
    } else {
        (gpui_kit::transparent_black(), pal.text, pal.border)
    };
    let mut d = div()
        .id(id)
        .flex()
        .flex_1()
        .min_w(px(CHOICE_MIN_W))
        .items_center()
        .justify_center()
        .px(px(SP_8))
        .py(px(SP_6))
        .rounded(px(R_6))
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_size(px(FS_12))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(fg)
        .whitespace_normal()
        .text_center()
        .child(label);
    if !disabled {
        d = d.cursor_pointer().on_click(on_click);
        if !selected {
            d = d
                .hover(move |st| st.bg(pal_c.overlay_hover).border_color(pal_c.border_strong))
                .active(move |st| st.bg(pal_c.overlay_active));
        } else {
            d = d.active(move |st| st.bg(pal_c.overlay_active));
        }
    }
    d.into_any_element()
}

/// 头部按钮（可指定宽度，文字不截断）。
#[allow(clippy::too_many_arguments)]
pub fn head_btn_w(
    pal: &Palette,
    id: &'static str,
    label: impl Into<SharedString>,
    icon: IconName,
    w: f32,
    kind: BtnKind,
    disabled: bool,
    tip: Option<&'static str>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    text_btn(
        pal,
        id,
        label,
        Some(icon),
        w,
        HEADER_BTN_H,
        kind,
        disabled,
        false,
        tip,
        on_click,
    )
}

// ───────────────────────────── 分隔与提示 ─────────────────────────────

pub fn hairline(pal: &Palette) -> AnyElement {
    div()
        .w_full()
        .h(px(HAIRLINE))
        .flex_none()
        .bg(pal.border)
        .into_any_element()
}

/// `circle-help` 图标 + tooltip（替换旧版 `[?]`）。
pub fn help_tip(pal: &Palette, id: &'static str, text: &'static str) -> AnyElement {
    let text: SharedString = text.into();
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(HELP_TIP_SIZE))
        .rounded(px(R_4))
        .text_color(pal.text_muted)
        .hover(move |st| st.text_color(pal.text))
        .child(ico(IconName::CircleQuestionMark, HELP_ICON))
        .tooltip(move |window, cx| make_tooltip(text.clone(), window, cx))
        .into_any_element()
}

/// 区块：12px muted 标题（可带 help）+ 内容列。
pub fn section(
    pal: &Palette,
    title: &'static str,
    help: Option<(&'static str, &'static str)>,
    child: impl IntoElement,
) -> AnyElement {
    let mut title_row = div().flex().items_center().gap(px(SP_4)).child(
        div()
            .text_size(px(FS_12))
            .text_color(pal.text_muted)
            .child(title),
    );
    if let Some((id, text)) = help {
        title_row = title_row.child(help_tip(pal, id, text));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(SP_8))
        .w_full()
        .child(title_row)
        .child(child)
        .into_any_element()
}

/// 两列表单行：label 宽 120 + 控件。
pub fn field_row(
    pal: &Palette,
    label: &'static str,
    label_w: f32,
    control: impl IntoElement,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(SP_8))
        .w_full()
        .child(
            div()
                .w(px(label_w))
                .flex_none()
                .text_size(px(FS_12))
                .text_color(pal.text)
                .child(label),
        )
        .child(div().flex_1().min_w(px(0.0)).child(control))
        .into_any_element()
}

/// 11px muted 的小标签。
pub fn mini_label(pal: &Palette, text: &'static str) -> AnyElement {
    div()
        .text_size(px(FS_11))
        .text_color(pal.text_muted)
        .child(text)
        .into_any_element()
}

pub fn mono(
    text: impl Into<SharedString>,
    size: f32,
    _pal: &Palette,
    color: gpui_kit::Hsla,
) -> AnyElement {
    let tk_mono = crate::theme::mono_font_name();
    div()
        .font_family(tk_mono)
        .text_size(px(size))
        .text_color(color)
        .child(text.into())
        .into_any_element()
}

/// 静态提示用的空 tooltip 占位（供非交互元素复用 Tooltip 样式）。
#[allow(dead_code)]
pub fn tooltip_text(text: &str) -> SharedString {
    SharedString::from(text.to_string())
}

#[allow(dead_code)]
pub fn icon_path(icon: IconName) -> SharedString {
    icon.path()
}
