//! 区块头（48 高）：标题 + 当前视图动作插槽；以及「新建」下拉菜单。

use std::path::PathBuf;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, ClickEvent, Context, IntoElement, SharedString, Window, div, px};

use gpui_kit::assets::IconName;
use gpui_kit::component::select::Select;
use gpui_kit::component::tooltip::Tooltip;

use crate::app::{ActiveView, AppRoot};
use crate::theme::*;
use crate::ui::widgets::{BtnKind, head_btn, head_btn_w, ico, icon_btn};

pub fn render_header(
    root: &AppRoot,
    tk: &Tokens,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let pal = tk.colors;
    let mut row = div()
        .flex()
        .flex_none()
        .items_center()
        .w_full()
        .h(px(HEADER_H))
        .pl(px(SP_12))
        .pr(px(SP_8))
        .border_b_1()
        .border_color(pal.border)
        .bg(pal.bg);

    if root.active == ActiveView::Templates {
        row = row
            .gap(px(HEADER_GAP))
            .child(
                div()
                    .flex_none()
                    .text_size(px(FS_18))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(pal.text)
                    .child(root.active.title()),
            )
            .child(
                // 窄屏下由剩余宽度决定下拉框宽度，不再写死 185。
                div().flex_1().min_w(px(0.0)).child(
                    Select::new(&root.template_vm.sel_config)
                        .w_full()
                        .h(px(CONTROL_H))
                        .placeholder("请选择模板")
                        .menu_width(px(MENU_W)),
                ),
            )
            .child(icon_btn(
                &pal,
                "tpl-open-folder",
                IconName::FolderOpen,
                HEADER_ICON_BTN,
                HEADER_ICON,
                Some("打开文件夹"),
                false,
                false,
                cx.listener(|this, _, window, cx| {
                    this.open_active_template_folder(window, cx);
                    cx.notify();
                }),
            ))
            .child(head_btn(
                &pal,
                "tpl-save",
                "保存",
                IconName::Save,
                BtnKind::Outline,
                !root.template_dirty(),
                None,
                cx.listener(|this, _, window, cx| {
                    this.save_template(window, cx);
                    cx.notify();
                }),
            ));
        return row.into_any_element();
    }

    row = row
        .justify_between()
        .child(
            div()
                .flex_none()
                .text_size(px(FS_18))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(pal.text)
                .child(root.active.title()),
        )
        .child(match root.active {
            ActiveView::Translating => {
                let empty = root.store.unfinished.is_empty();
                div()
                    .flex()
                    .items_center()
                    .gap(px(HEADER_GAP))
                    .child(icon_btn(
                        &pal,
                        "un-start-all",
                        IconName::Play,
                        HEADER_ICON_BTN,
                        HEADER_ICON,
                        Some("全部开始"),
                        empty,
                        false,
                        cx.listener(|this, _, window, cx| {
                            this.start_all(window, cx);
                            cx.notify();
                        }),
                    ))
                    .child(icon_btn(
                        &pal,
                        "un-pause-all",
                        IconName::Pause,
                        HEADER_ICON_BTN,
                        HEADER_ICON,
                        Some("全部暂停"),
                        empty,
                        false,
                        cx.listener(|this, _, _window, cx| {
                            this.pause_all(cx);
                            cx.notify();
                        }),
                    ))
                    .child(new_task_button(
                        &pal,
                        root.show_new_menu,
                        cx.listener(|this, _, _window, cx| {
                            this.show_new_menu = !this.show_new_menu;
                            this.show_model_panel = false;
                            cx.notify();
                        }),
                    ))
            }
            ActiveView::Completed => {
                let empty = root.store.completed.is_empty();
                div().flex().items_center().child(head_btn(
                    &pal,
                    "cp-clear",
                    "清空",
                    IconName::Trash,
                    BtnKind::Outline,
                    empty,
                    Some("清空全部已完成任务"),
                    cx.listener(|this, _, window, cx| {
                        this.open_confirm_clear_completed(window, cx);
                        cx.notify();
                    }),
                ))
            }
            ActiveView::Manual => div().flex().items_center().child(head_btn_w(
                &pal,
                "manual-settings",
                "提示词与参数",
                IconName::SlidersHorizontal,
                TEXT_BTN_WIDE,
                BtnKind::Outline,
                false,
                None,
                cx.listener(|this, _, window, cx| {
                    this.open_manual_settings_dialog(window, cx);
                    cx.notify();
                }),
            )),
            ActiveView::Settings => {
                let can_apply = root.settings_dirty(cx);
                div().flex().items_center().child(head_btn(
                    &pal,
                    "set-apply",
                    "应用",
                    IconName::Check,
                    BtnKind::Primary,
                    !can_apply,
                    None,
                    cx.listener(|this, _, window, cx| {
                        this.apply_settings(window, cx);
                        cx.notify();
                    }),
                ))
            }
            ActiveView::Logs => {
                let empty = root.logs.is_empty();
                let copied = root.logs_copied;
                div()
                    .flex()
                    .items_center()
                    .gap(px(HEADER_GAP))
                    .child(head_btn_w(
                        &pal,
                        "logs-copy",
                        if copied { "已复制" } else { "复制全部" },
                        if copied { IconName::Check } else { IconName::Copy },
                        TEXT_BTN_WIDE,
                        BtnKind::Outline,
                        empty,
                        if copied {
                            Some("已复制到剪贴板")
                        } else {
                            Some("复制全部日志到剪贴板")
                        },
                        cx.listener(|this, _, _window, cx| {
                            this.copy_all_logs(cx);
                            cx.notify();
                        }),
                    ))
                    .child(head_btn(
                        &pal,
                        "logs-clear",
                        "清空",
                        IconName::Trash,
                        BtnKind::Outline,
                        empty,
                        None,
                        cx.listener(|this, _, _window, cx| {
                            this.clear_logs();
                            cx.notify();
                        }),
                    ))
            }
            ActiveView::Templates => div(),
        });
    let _ = window;
    row.into_any_element()
}

fn new_task_button(
    pal: &Palette,
    expanded: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let pal_c = *pal;
    let mut b = div()
        .id("un-new")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(SP_4))
        .h(px(HEADER_BTN_H))
        .w(px(TEXT_BTN_W))
        .rounded(px(R_6))
        .border_1()
        .border_color(pal.border)
        .text_color(pal.text)
        .text_size(px(FS_12))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .cursor_pointer()
        .child(ico(IconName::Plus, ACTION_ICON))
        .child("新建")
        .child(ico(IconName::ChevronDown, INLINE_ICON))
        .on_click(on_click);
    if expanded {
        b = b.bg(pal.overlay_active).border_color(pal.border_strong);
    } else {
        b = b
            .hover(move |st| st.bg(pal_c.overlay_hover).border_color(pal_c.border_strong))
            .active(move |st| st.bg(pal_c.overlay_active));
    }
    b.into_any_element()
}

/// 新建下拉菜单：绝对定位在「新建」按钮下方。
pub fn render_new_menu(
    root: &AppRoot,
    tk: &Tokens,
    _window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let pal = tk.colors;
    let _ = root;
    let item = |id: &'static str,
                icon: IconName,
                label: &'static str,
                tip: &'static str,
                on_click: Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>| {
        let tip: SharedString = tip.into();
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(SP_8))
            .h(px(MENU_ITEM_H))
            .px(px(SP_8))
            .rounded(px(R_4))
            .text_color(pal.text)
            .text_size(px(FS_12))
            .cursor_pointer()
            .hover(move |st| st.bg(pal.overlay_hover))
            .child(ico(icon, CARD_ICON))
            .child(label)
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(move |ev, window, cx| on_click(ev, window, cx))
    };

    let file_click: Box<dyn Fn(&ClickEvent, &mut Window, &mut App)> =
        Box::new(cx.listener(|this, _, window, cx| {
            this.show_new_menu = false;
            let files = crate::ui::file_dialog::pick_files();
            for f in files {
                this.add_task_from_path(f, window, cx);
            }
            cx.notify();
        }));
    let folder_click: Box<dyn Fn(&ClickEvent, &mut Window, &mut App)> =
        Box::new(cx.listener(|this, _, window, cx| {
            this.show_new_menu = false;
            if let Some(dir) = crate::ui::file_dialog::pick_folder() {
                this.add_task_from_path(dir, window, cx);
            }
            cx.notify();
        }));

    div()
        .id("new-menu")
        .absolute()
        .top(px(TITLEBAR_H + HEADER_H - SP_6))
        .right(px(SP_8))
        .w(px(NEW_MENU_W))
        .p(px(SP_4))
        .flex()
        .flex_col()
        .gap(px(SP_2))
        .bg(pal.raised)
        .border_1()
        .border_color(pal.border)
        .rounded(px(R_6))
        .shadow_lg()
        .occlude()
        .child(item(
            "new-menu-file",
            IconName::FileText,
            "文件",
            "从文件创建翻译任务，支持 json / srt / txt",
            file_click,
        ))
        .child(item(
            "new-menu-folder",
            IconName::Folder,
            "文件夹",
            "从文件夹创建翻译任务，支持 T++ 导出的文件夹",
            folder_click,
        ))
        .into_any_element()
}

#[allow(dead_code)]
pub fn _unused(_: PathBuf) {}
