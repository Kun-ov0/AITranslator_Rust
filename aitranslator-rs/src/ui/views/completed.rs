//! 已完成视图（P5）：已完成任务卡（无进度条 / 百分比）。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, IntoElement, SharedString, Window, div, px};

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;

use crate::app::AppRoot;
use crate::core::task::Task;
use crate::theme::*;
use crate::ui::widgets::icon_btn;

pub fn render(
    root: &mut AppRoot,
    tk: &Tokens,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let pal = tk.colors;
    if root.store.completed.is_empty() {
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
                    .child("暂无已完成任务"),
            )
            .into_any_element();
    }

    let mut list = div()
        .id("completed-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .px(px(LIST_INSET_X))
        .pt(px(SP_4))
        .overflow_y_scroll()
        .track_scroll(&root.done_scroll)
        .on_scroll(cx.listener(|_, _, _, cx| cx.notify()));

    let completed = &root.store.completed;
    let n = completed.len();
    let row_h = DONE_CARD_H + CARD_GAP;
    let top = (-root.done_scroll.offset().y).max(px(0.0)).to_f64();
    let first = ((top / row_h as f64).floor() as usize).min(n.saturating_sub(1));
    let view_h = (window.viewport_size().height.to_f64() as f32
        - TITLEBAR_H
        - HEADER_H
        - MODEL_BAR_H)
        .max(DONE_CARD_H);
    let visible = (view_h / row_h).ceil() as usize + 2;
    let end = (first + visible).min(n);
    if first > 0 {
        list = list.child(div().flex_none().h(px(first as f32 * row_h)));
    }
    for task in &completed[first..end] {
        list = list.child(
            div()
                .flex_none()
                .w_full()
                .pb(px(CARD_GAP))
                .child(completed_card(task, &pal, cx)),
        );
    }
    if end < n {
        list = list.child(div().flex_none().h(px((n - end) as f32 * row_h)));
    }
    list.into_any_element()
}

fn completed_card(task: &Task, pal: &Palette, cx: &mut Context<AppRoot>) -> AnyElement {
    let dic = task.dic_name.clone();
    let name_tip: SharedString = task.file_name.clone().into();
    let name_id: SharedString = format!("done-name-{}", task.dic_name).into();

    // 常驻图标按钮 + Tooltip，不再挤占文件名宽度。
    let folder = {
        let d = dic.clone();
        icon_btn(
            pal,
            "done-folder",
            IconName::FolderOpen,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("打开文件夹"),
            false,
            false,
            cx.listener(move |this, _, window, cx| {
                this.open_task_folder(&d, window, cx);
                cx.notify();
            }),
        )
    };
    let delete = {
        let d = dic.clone();
        icon_btn(
            pal,
            "done-delete",
            IconName::X,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("删除"),
            false,
            false,
            cx.listener(move |this, _, window, cx| {
                this.open_delete_task_confirm(&d, window, cx);
                cx.notify();
            }),
        )
    };

    let info = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.0))
        .justify_center()
        .gap(px(SP_2))
        .child(
            div()
                .id(name_id)
                .w_full()
                .text_size(px(FS_12))
                .text_color(pal.text)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(task.file_name.clone())
                .tooltip(move |window, cx| Tooltip::new(name_tip.clone()).build(window, cx)),
        )
        .child(
            div()
                .text_size(px(FS_11))
                .text_color(pal.text_muted)
                .child("已完成"),
        );

    let pal_c = *pal;
    div()
        .id(SharedString::from(format!("done-{}", task.dic_name)))
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .w_full()
        .h(px(DONE_CARD_H))
        .px(px(CARD_PAD_X))
        .py(px(DONE_CARD_PAD_Y))
        .bg(pal.surface)
        .border_1()
        .border_color(pal.border)
        .rounded(px(R_6))
        .hover(move |st| st.border_color(pal_c.border_strong))
        .child(info)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(SP_2))
                .child(folder)
                .child(delete),
        )
        .into_any_element()
}
