//! 主壳：标题栏、侧栏 +（区块头 + 内容区）、模型条与浮层。

use gpui_kit::component::WindowExt;
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ExternalPaths, FileDropEvent, IntoElement, MouseDownEvent, Window, WindowControlArea,
    div, px,
};

use crate::app::{ActiveView, AppRoot};
use crate::theme::*;
use crate::ui::widgets::icon_btn;
use gpui_kit::assets::IconName;

const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

pub fn render_shell(
    root: &mut AppRoot,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> impl IntoElement {
    let tk = crate::theme::tokens(cx);
    let pal = tk.colors;
    let weak = cx.entity().downgrade();
    let weak_drag = weak.clone();
    let weak_exit = weak.clone();

    // ── 标题栏 ──
    let titlebar = div()
        .flex()
        .flex_none()
        .items_center()
        .w_full()
        .h(px(TITLEBAR_H))
        .bg(pal.chrome)
        .child(
            div()
                .id("titlebar-drag")
                .flex()
                .items_center()
                .flex_1()
                .h_full()
                .pl(px(SP_12))
                .gap(px(SP_8))
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| {
                    window.start_window_move()
                })
                .child(
                    div()
                        .text_size(px(FS_14))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(pal.text)
                        .child("AI Translator"),
                )
                .child(
                    div()
                        .text_size(px(FS_11))
                        .text_color(pal.text_muted)
                        .child(VERSION),
                ),
        )
        .child(
            div()
                .id("titlebar-actions")
                .flex()
                .flex_none()
                .items_center()
                .gap(px(SP_2))
                .pr(px(SP_4))
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation()
                })
                .child(icon_btn(
                    &pal,
                    "title-update",
                    IconName::ArrowDownToLine,
                    24.0,
                    14.0,
                    Some("检查更新"),
                    false,
                    false,
                    cx.listener(|this, _, window, cx| {
                        this.open_check_update_dialog(window, cx);
                        cx.notify();
                    }),
                ))
                .child(icon_btn(
                    &pal,
                    "title-statement",
                    IconName::Info,
                    24.0,
                    14.0,
                    Some("软件声明"),
                    false,
                    false,
                    cx.listener(|this, _, window, cx| {
                        this.show_declaration_dialog(window, cx);
                        cx.notify();
                    }),
                ))
                .child(icon_btn(
                    &pal,
                    "title-min",
                    IconName::Minus,
                    24.0,
                    14.0,
                    Some("最小化"),
                    false,
                    false,
                    cx.listener(|this, _, window, cx| {
                        this.hide_to_tray(window, cx);
                        cx.notify();
                    }),
                ))
                .child(icon_btn(
                    &pal,
                    "title-close",
                    IconName::X,
                    24.0,
                    14.0,
                    Some("关闭"),
                    false,
                    true,
                    cx.listener(|this, _, window, cx| {
                        this.quit_app(window, cx);
                    }),
                )),
        );

    // ── 主体 ──
    let body = div()
        .flex()
        .flex_row()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .child(crate::ui::sidebar::render_sidebar(root, window, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .child(crate::ui::header::render_header(root, &tk, window, cx))
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h(px(0.0))
                        .w_full()
                        .pb(px(MODEL_BAR_H))
                        .child(crate::ui::views::render_view(root, &tk, window, cx)),
                ),
        );

    // ── 模型条（占位，P10 完成） ──
    let model_bar = crate::ui::model_panel::render_model_bar(root, &tk, window, cx);

    let mut root_div = div()
        .id("app-root")
        .key_context("AITranslator")
        .track_focus(&root.focus)
        .relative()
        .flex()
        .flex_col()
        .size_full()
        .bg(pal.bg)
        .text_color(pal.text)
        .font_family(tk.ui_font.clone())
        .text_size(px(FS_12))
        .overflow_hidden()
        .on_action(cx.listener(|this, _: &crate::ui::View1, window, cx| {
            this.set_view(ActiveView::Translating, window, cx);
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &crate::ui::View2, window, cx| {
            this.set_view(ActiveView::Completed, window, cx);
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &crate::ui::View3, window, cx| {
            this.set_view(ActiveView::Manual, window, cx);
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &crate::ui::View4, window, cx| {
            this.set_view(ActiveView::Settings, window, cx);
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &crate::ui::View5, window, cx| {
            this.set_view(ActiveView::Templates, window, cx);
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &crate::ui::View6, window, cx| {
            this.set_view(ActiveView::Logs, window, cx);
            cx.notify();
        }))
        .on_action(
            cx.listener(|this, _: &crate::ui::ManualTranslate, window, cx| {
                this.trigger_manual_translate(window, cx);
                cx.notify();
            }),
        )
        .on_action(
            cx.listener(|this, _: &crate::ui::CloseOverlay, window, cx| {
                if window.has_active_dialog(cx) {
                    window.close_dialog(cx);
                    return;
                }
                this.show_new_menu = false;
                this.show_model_panel = false;
                cx.notify();
            }),
        )
        .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
            let paths = paths.paths().to_vec();
            this.drag_hover = false;
            this.drop_paths(paths, window, cx);
            cx.notify();
        }))
        .can_drop(|drag, _, _| drag.downcast_ref::<ExternalPaths>().is_some())
        .drag_over::<ExternalPaths>(move |style, _, _, cx| {
            let _ = weak_drag.update(cx, |this, cx| {
                if !this.drag_hover {
                    this.drag_hover = true;
                    cx.notify();
                }
            });
            style
        })
        .on_file_drop_exit(move |_: &FileDropEvent, _, cx| {
            let _ = weak_exit.update(cx, |this, cx| {
                if this.drag_hover {
                    this.drag_hover = false;
                    cx.notify();
                }
            });
        })
        .child(titlebar)
        .child(body)
        .child(model_bar);

    // ── 浮层：点击空白收起菜单 / 面板 ──
    if root.show_new_menu || root.show_model_panel {
        let backdrop = div()
            .id("overlay-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                gpui_kit::MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                    this.show_new_menu = false;
                    this.show_model_panel = false;
                    cx.notify();
                }),
            );
        root_div = root_div.child(backdrop);
    }
    if root.show_new_menu {
        root_div = root_div.child(crate::ui::header::render_new_menu(root, &tk, window, cx));
    }
    if root.show_model_panel {
        root_div = root_div.child(crate::ui::model_panel::render_panel(root, &tk, window, cx));
    }

    // ── 拖放悬停提示 ──
    if root.drag_hover {
        root_div = root_div.child(
            div()
                .absolute()
                .inset_0()
                .border_1()
                .border_color(pal.accent)
                .flex()
                .items_center()
                .justify_center()
                .bg(pal.scrim)
                .child(
                    div()
                        .text_size(px(FS_12))
                        .text_color(pal.text)
                        .child("松开以创建任务"),
                ),
        );
    }

    root_div
}
