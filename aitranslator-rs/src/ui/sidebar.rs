//! 左侧栏：6 个视图入口（50×50）。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Window, div, px};

use gpui_kit::assets::IconName;

use crate::app::{ActiveView, AppRoot};
use crate::theme::*;
use crate::ui::widgets::ico;

const RAIL_ITEMS: [(ActiveView, IconName, &str); 6] = [
    (ActiveView::Translating, IconName::ListTodo, "未完成"),
    (ActiveView::Completed, IconName::CircleCheck, "已完成"),
    (ActiveView::Manual, IconName::Languages, "手动翻译"),
    (ActiveView::Settings, IconName::Settings, "设置"),
    (ActiveView::Templates, IconName::Braces, "模板"),
    (ActiveView::Logs, IconName::ScrollText, "日志"),
];

pub fn render_sidebar(
    root: &AppRoot,
    _window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let tk = crate::theme::tokens(cx);
    let pal = tk.colors;
    let mut col = div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(RAIL_W))
        .h_full()
        .bg(pal.chrome)
        .border_r_1()
        .border_color(pal.border);
    for (view, icon, label) in RAIL_ITEMS {
        let selected = root.active == view;
        let id = match view {
            ActiveView::Translating => "rail-translating",
            ActiveView::Completed => "rail-completed",
            ActiveView::Manual => "rail-manual",
            ActiveView::Settings => "rail-settings",
            ActiveView::Templates => "rail-templates",
            ActiveView::Logs => "rail-logs",
        };
        let fg = if selected { pal.accent } else { pal.text_muted };
        let mut item = div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w_full()
            .h(px(RAIL_W))
            .rounded(px(R_4))
            .text_color(fg)
            .child(ico(icon, 18.0))
            .on_click(
                cx.listener(move |this, _: &gpui_kit::ClickEvent, window, cx| {
                    this.set_view(view, window, cx);
                    cx.notify();
                }),
            );
        if selected {
            item = item.bg(pal.accent_soft);
        } else {
            item = item.hover(move |st| st.bg(pal.overlay_hover).text_color(pal.text));
        }
        let tip: gpui_kit::SharedString = label.into();
        item = item.tooltip(move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
        });
        col = col.child(item);
    }
    col.into_any_element()
}

#[allow(dead_code)]
pub fn dummy(_: &mut App, _: &mut Window) {}
