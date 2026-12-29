//! 日志视图（P7）：12px muted 自动换行，缓冲 200 行，贴底跟随。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, IntoElement, Window, div, px};

use crate::app::AppRoot;
use crate::theme::*;

pub fn render(
    root: &mut AppRoot,
    tk: &Tokens,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let pal = tk.colors;
    if root.logs.is_empty() {
        return div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .child(
                div()
                    .text_size(px(FS_12))
                    .text_color(pal.text_muted)
                    .child("暂无日志"),
            )
            .into_any_element();
    }

    // 预折行后按固定行高虚拟滚动：只渲染视口内的若干行。
    let mut rows: Vec<String> = Vec::new();
    for line in &root.logs {
        let full = format!("[{}]{}", line.stamp, line.msg);
        for seg in full.split('\n') {
            let mut cur = String::new();
            let mut units = 0usize;
            for ch in seg.chars() {
                let w = if ch.is_ascii() { 1 } else { 2 };
                if units + w > 54 && !cur.is_empty() {
                    rows.push(std::mem::take(&mut cur));
                    units = 0;
                }
                cur.push(ch);
                units += w;
            }
            if !cur.is_empty() {
                rows.push(cur);
            }
        }
    }
    if rows.is_empty() {
        rows.push(String::new());
    }
    let total = rows.len();
    let top = (-root.log_scroll.offset().y).max(px(0.0)).to_f64();
    let first = ((top / LOG_LINE_H as f64).floor() as usize).min(total.saturating_sub(1));
    let view_h = (window.viewport_size().height.to_f64() as f32
        - TITLEBAR_H
        - HEADER_H
        - MODEL_BAR_H)
        .max(LOG_LINE_H);
    let visible = (view_h / LOG_LINE_H).ceil() as usize + 2;
    let end = (first + visible).min(total);

    let mut list = div()
        .id("logs-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .overflow_y_scroll()
        .track_scroll(&root.log_scroll)
        .on_scroll(
            cx.listener(|this, ev: &gpui_kit::ScrollEvent, _window, cx| {
                let dy = ev.delta.pixel_delta(px(SP_16)).y;
                if dy > px(0.0) {
                    this.log_follow = false;
                }
                cx.notify();
            }),
        );
    if first > 0 {
        list = list.child(div().flex_none().h(px(first as f32 * LOG_LINE_H)));
    }
    for line in &rows[first..end] {
        list = list.child(
            div()
                .flex_none()
                .w_full()
                .h(px(LOG_LINE_H))
                .line_height(px(LOG_LINE_H))
                .px(px(LOG_PAD_X))
                .text_size(px(FS_12))
                .text_color(pal.text_muted)
                .whitespace_nowrap()
                .overflow_hidden()
                .child(line.clone()),
        );
    }
    if end < total {
        list = list.child(div().flex_none().h(px((total - end) as f32 * LOG_LINE_H)));
    }
    list.into_any_element()
}
