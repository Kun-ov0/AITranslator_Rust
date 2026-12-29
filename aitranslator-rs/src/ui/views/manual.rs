//! 手动翻译视图（P6）。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, IntoElement, Window, div, px};

use gpui_kit::component::Sizable;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::spinner::Spinner;

use crate::app::AppRoot;
use crate::core::config::CommunicatorType;
use crate::theme::*;

pub fn render(
    root: &mut AppRoot,
    tk: &Tokens,
    _window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let pal = tk.colors;
    let enabled = root.manual_enabled();
    let busy = root.manual.busy;
    let has_running = root.has_running_task();
    let is_llama = !matches!(root.comm.communicator_type, CommunicatorType::OpenAi);
    let llama_not_loaded = is_llama && !root.comm_loaded;

    let mut col = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .px(px(SP_12))
        .pt(px(SP_12))
        .pb(px(SP_12))
        .gap(px(SP_8))
        .child(
            div()
                .flex_none()
                .text_size(px(FS_12))
                .text_color(pal.text_muted)
                .child("在下方输入要手动翻译的文本"),
        );
    if has_running {
        col = col.child(
            div()
                .flex_none()
                .text_size(px(FS_12))
                .text_color(pal.danger)
                .child("手动翻译会和翻译任务抢占翻译资源，请先暂停翻译任务"),
        );
    }
    if llama_not_loaded {
        col = col.child(
            div()
                .flex_none()
                .text_size(px(FS_12))
                .text_color(pal.danger)
                .child("请先加载模型"),
        );
    }

    let input = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .gap(px(SP_4))
        .child(
            div()
                .flex_none()
                .text_size(px(FS_12))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(pal.text)
                .child("原文"),
        )
        .child(
            div().flex().flex_1().min_h(px(0.0)).w_full().child(
                Textarea::new(&root.manual.input)
                    .w_full()
                    .h_full()
                    .p(px(SP_8))
                    .text_size(px(FS_13))
                    .disabled(!enabled || busy),
            ),
        );

    let btn = if busy {
        div()
            .id("manual-translate")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(SP_6))
            .w_full()
            .h(px(BUTTON_H))
            .rounded(px(R_6))
            .bg(pal.accent)
            .text_color(pal.on_accent)
            .text_size(px(FS_13))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .child(Spinner::new().with_size(px(SPINNER_SM)).color(pal.on_accent))
            .child("翻译中…")
    } else if enabled {
        let pal_c = pal;
        div()
            .id("manual-translate")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w_full()
            .h(px(BUTTON_H))
            .rounded(px(R_6))
            .bg(pal.accent)
            .text_color(pal.on_accent)
            .text_size(px(FS_13))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(move |st| st.bg(pal_c.accent_hover))
            .on_click(cx.listener(|this, _, window, cx| {
                this.trigger_manual_translate(window, cx);
                cx.notify();
            }))
            .child("翻译")
    } else {
        div()
            .id("manual-translate")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w_full()
            .h(px(BUTTON_H))
            .rounded(px(R_6))
            .bg(pal.accent)
            .text_color(pal.on_accent)
            .text_size(px(FS_13))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .child("翻译")
    };

    let output = div()
        .id("manual-output")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .bg(pal.surface)
        .border_1()
        .border_color(pal.border)
        .rounded(px(R_6))
        .p(px(SP_8))
        .overflow_y_scroll()
        .text_size(px(FS_13))
        .text_color(pal.text)
        .child(root.manual.output.clone());

    let mut body = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .gap(px(SP_8))
        .child(input)
        .child(btn);
    if let Some(err) = &root.manual.error {
        body = body.child(
            div()
                .flex_none()
                .text_size(px(FS_12))
                .text_color(pal.danger)
                .whitespace_normal()
                .child(err.clone()),
        );
    }
    body = body.child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .gap(px(SP_4))
            .child(
                div()
                    .flex_none()
                    .text_size(px(FS_12))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(pal.text)
                    .child("译文"),
            )
            .child(output),
    );

    if !enabled {
        col = col.opacity(0.45).child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .occlude()
                .child(body),
        );
    } else {
        col = col.child(body);
    }
    col.into_any_element()
}
