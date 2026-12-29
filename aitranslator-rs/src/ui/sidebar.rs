//! 左侧窄栏（56px）：图标 + 两字短标签；底部主题切换与软件声明。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, SharedString, Window, div, px};

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;

use crate::app::{ActiveView, AppRoot};
use crate::theme::*;
use crate::ui::widgets::{ico, icon_btn};

const RAIL_ITEMS: [(ActiveView, IconName, &str, &str); 6] = [
    (ActiveView::Translating, IconName::ListTodo, "翻译", "未完成任务"),
    (ActiveView::Completed, IconName::CircleCheck, "完成", "已完成任务"),
    (ActiveView::Manual, IconName::Languages, "手动", "手动翻译"),
    (ActiveView::Templates, IconName::Braces, "模板", "模板"),
    (ActiveView::Logs, IconName::ScrollText, "日志", "日志"),
    (ActiveView::Settings, IconName::Settings, "设置", "设置"),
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
        .items_center()
        .w(px(RAIL_W))
        .h_full()
        .bg(pal.chrome)
        .border_r_1()
        .border_color(pal.border)
        .px(px(SP_4))
        .pt(px(SP_6));

    // 顺序：翻译、完成、手动、模板、日志、模型、设置
    for (view, icon, short, full) in RAIL_ITEMS {
        if view == ActiveView::Settings {
            // 模型入口排在设置之前。
            col = col.child(model_item(root, &pal, cx));
        }
        let selected = root.active == view && !root.show_model_panel;
        let id = match view {
            ActiveView::Translating => "rail-translating",
            ActiveView::Completed => "rail-completed",
            ActiveView::Manual => "rail-manual",
            ActiveView::Settings => "rail-settings",
            ActiveView::Templates => "rail-templates",
            ActiveView::Logs => "rail-logs",
        };
        let detail = match view {
            ActiveView::Translating => format!("{} 项", root.store.unfinished.len()),
            ActiveView::Completed => format!("{} 项", root.store.completed.len()),
            ActiveView::Manual => "手动翻译".to_string(),
            ActiveView::Templates => format!("{} 个", root.templates.template_configs.len()),
            ActiveView::Logs => format!("{} 条", root.logs.len()),
            ActiveView::Settings => "设置".to_string(),
        };
        let tip: SharedString = format!("{} · {}", full, detail).into();
        let fg = if selected { pal.accent } else { pal.text_muted };
        let mut item = div()
            .id(id)
            .flex()
            .flex_none()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(SP_2))
            .w_full()
            .h(px(RAIL_ITEM_H))
            .mb(px(SP_2))
            .rounded(px(R_6))
            .text_color(fg)
            .child(ico(icon, NAV_ICON))
            .child(
                div()
                    .text_size(px(FS_11))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .child(short),
            )
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(
                cx.listener(move |this, _: &gpui_kit::ClickEvent, window, cx| {
                    this.show_model_panel = false;
                    this.set_view(view, window, cx);
                    cx.notify();
                }),
            );
        if selected {
            item = item.bg(pal.accent_soft);
        } else {
            item = item.hover(move |st| st.bg(pal.overlay_hover).text_color(pal.text));
        }
        col = col.child(item);
    }

    // 底部：主题切换 + 软件声明
    let theme_icon = if root.dark_theme {
        IconName::Sun
    } else {
        IconName::Moon
    };
    let theme_tip = if root.dark_theme {
        "切换为浅色主题"
    } else {
        "切换为深色主题"
    };
    let bottom = div()
        .flex()
        .flex_none()
        .flex_col()
        .items_center()
        .gap(px(SP_4))
        .pb(px(SP_8))
        .child(icon_btn(
            &pal,
            "rail-theme",
            theme_icon,
            ICON_BTN_HEADER,
            HEADER_ICON,
            Some(theme_tip),
            false,
            false,
            cx.listener(|this, _, _window, cx| {
                this.dark_theme = !this.dark_theme;
                crate::theme::set_dark(cx, this.dark_theme);
                cx.notify();
            }),
        ))
        .child(icon_btn(
            &pal,
            "rail-statement",
            IconName::Info,
            ICON_BTN_HEADER,
            HEADER_ICON,
            Some("软件声明"),
            false,
            false,
            cx.listener(|this, _, window, cx| {
                this.show_declaration_dialog(window, cx);
                cx.notify();
            }),
        ));
    col = col.child(div().flex_1()).child(bottom);
    col.into_any_element()
}

fn model_item(root: &AppRoot, pal: &Palette, cx: &mut Context<AppRoot>) -> AnyElement {
    let selected = root.show_model_panel;
    let status = root.model_bar_text();
    let tip: SharedString = format!("模型加载 · {}", status).into();
    let fg = if selected { pal.accent } else { pal.text_muted };
    let pal_c = *pal;
    let mut item = div()
        .id("rail-model")
        .flex()
        .flex_none()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(SP_2))
        .w_full()
        .h(px(RAIL_ITEM_H))
        .mb(px(SP_2))
        .rounded(px(R_6))
        .text_color(fg)
        .child(ico(IconName::Cpu, NAV_ICON))
        .child(
            div()
                .text_size(px(FS_11))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .child("模型"),
        )
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .on_click(cx.listener(|this, _, _window, cx| {
            this.show_model_panel = !this.show_model_panel;
            this.show_new_menu = false;
            cx.notify();
        }));
    if selected {
        item = item.bg(pal.accent_soft);
    } else {
        item = item.hover(move |st| st.bg(pal_c.overlay_hover).text_color(pal_c.text));
    }
    item.into_any_element()
}
