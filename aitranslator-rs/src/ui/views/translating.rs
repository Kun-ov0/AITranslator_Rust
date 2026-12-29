//! 未完成任务视图（P4）：任务卡列表、动作列、进度与空状态。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, IntoElement, SharedString, Window, div, px, relative};

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;

use crate::app::AppRoot;
use crate::core::config::TaskState;
use crate::core::task::Task;
use crate::theme::*;
use crate::ui::widgets::icon_btn;

pub fn state_label(state: TaskState) -> &'static str {
    match state {
        TaskState::Initialized => "已初始化",
        TaskState::Cleaning => "清理中",
        TaskState::WaitTranslate => "等待翻译",
        TaskState::Translating => "正在翻译",
        TaskState::WaitPause => "正在暂停",
        TaskState::Pause => "暂停",
        TaskState::WaitMerge => "等待合并",
        TaskState::Merging => "正在合并",
        TaskState::Completed => "已完成",
    }
}

pub fn render(
    root: &mut AppRoot,
    tk: &Tokens,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let pal = tk.colors;
    if root.store.unfinished.is_empty() {
        return div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(SP_6))
            .child(
                div()
                    .text_size(px(FS_12))
                    .text_color(pal.text_muted)
                    .child("暂无未完成任务"),
            )
            .child(
                div()
                    .text_size(px(FS_11))
                    .text_color(pal.text_muted)
                    .child("拖入 json / srt / txt 文件或 T++ 文件夹，或点击「新建」"),
            )
            .into_any_element();
    }

    let mut list = div()
        .id("unfinished-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .px(px(LIST_INSET_X))
        .pt(px(SP_4))
        .overflow_y_scroll()
        .track_scroll(&root.list_scroll)
        .on_scroll(cx.listener(|_, _, _, cx| cx.notify()));

    let n = root.store.unfinished.len();
    let row_h = CARD_H + CARD_GAP;
    let top = (-root.list_scroll.offset().y).max(px(0.0)).to_f64();
    let first = ((top / row_h as f64).floor() as usize).min(n.saturating_sub(1));
    let view_h = (window.viewport_size().height.to_f64() as f32
        - TITLEBAR_H
        - HEADER_H
        - MODEL_BAR_H)
        .max(CARD_H);
    let visible = (view_h / row_h).ceil() as usize + 2;
    let end = (first + visible).min(n);
    if first > 0 {
        list = list.child(div().flex_none().h(px(first as f32 * row_h)));
    }
    for task in &root.store.unfinished[first..end] {
        list = list.child(
            div()
                .flex_none()
                .w_full()
                .pb(px(CARD_GAP))
                .child(task_card(task, &pal, root, cx)),
        );
    }
    if end < n {
        list = list.child(div().flex_none().h(px((n - end) as f32 * row_h)));
    }
    list.into_any_element()
}

fn task_card(task: &Task, pal: &Palette, root: &AppRoot, cx: &mut Context<AppRoot>) -> AnyElement {
    let dic = task.dic_name.clone();
    let state = task.state;
    let active_play_state = matches!(
        state,
        TaskState::WaitTranslate
            | TaskState::Translating
            | TaskState::WaitPause
            | TaskState::Cleaning
    );
    let show_settings = !matches!(
        state,
        TaskState::WaitTranslate
            | TaskState::Translating
            | TaskState::WaitPause
            | TaskState::WaitMerge
            | TaskState::Merging
            | TaskState::Cleaning
    );
    let show_retry_merge = state == TaskState::WaitMerge;
    let hide_play = matches!(state, TaskState::WaitMerge | TaskState::Merging);
    let _ = root;

    // ── 底部右侧动作行 ──
    let mut actions = div().flex().flex_none().items_center().gap(px(SP_2));
    if show_settings {
        let d = dic.clone();
        actions = actions.child(icon_btn(
            pal,
            "task-settings",
            IconName::SlidersHorizontal,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("翻译参数"),
            false,
            false,
            cx.listener(move |this, _, window, cx| {
                this.open_task_settings_dialog(&d, window, cx);
                cx.notify();
            }),
        ));
    }
    if show_retry_merge {
        let d = dic.clone();
        actions = actions.child(icon_btn(
            pal,
            "task-retry",
            IconName::RotateCcw,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("重翻错误部分"),
            false,
            false,
            cx.listener(move |this, _, window, cx| {
                this.retry_failed(&d, window, cx);
                cx.notify();
            }),
        ));
        let d = dic.clone();
        actions = actions.child(icon_btn(
            pal,
            "task-merge",
            IconName::GitMerge,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("合并"),
            false,
            false,
            cx.listener(move |this, _, window, cx| {
                this.request_merge(&d, window, cx);
                cx.notify();
            }),
        ));
    }
    {
        let d = dic.clone();
        actions = actions.child(icon_btn(
            pal,
            "task-folder",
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
        ));
    }
    if !hide_play {
        let d = dic.clone();
        let (icon, tip) = if active_play_state {
            (IconName::Pause, "暂停")
        } else {
            (IconName::Play, "开始")
        };
        actions = actions.child(icon_btn(
            pal,
            "task-play",
            icon,
            ICON_BTN_CARD,
            CARD_ICON,
            Some(tip),
            false,
            false,
            cx.listener(move |this, _, window, cx| {
                this.toggle_task_play(&d, window, cx);
                cx.notify();
            }),
        ));
    }
    {
        let d = dic.clone();
        actions = actions.child(icon_btn(
            pal,
            "task-delete",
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
        ));
    }

    // ── 上行：文件名独占整行，不再被操作按钮挤压 ──
    let name_tip: SharedString = task.file_name.clone().into();
    let name_id: SharedString = format!("task-name-{}", task.dic_name).into();
    let title = div()
        .id(name_id)
        .w_full()
        .text_size(px(FS_12))
        .text_color(pal.text)
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .child(task.file_name.clone())
        .tooltip(move |window, cx| Tooltip::new(name_tip.clone()).build(window, cx));

    // ── 下行左侧：进度、状态、速度 ──
    let mut status = div()
        .flex()
        .items_center()
        .gap(px(SP_6))
        .min_w(px(0.0))
        .overflow_hidden()
        .child(
            div()
                .flex_none()
                .w(px(PERCENT_COL_W))
                .flex()
                .justify_end()
                .font_family(mono_font_name())
                .text_size(px(FS_12))
                .text_color(pal.text)
                .child(format!("{:.2}%", task.progress.clamp(0.0, 100.0))),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(FS_12))
                .text_color(pal.text_muted)
                .whitespace_nowrap()
                .child(state_label(state)),
        );
    if state == TaskState::Translating {
        status = status.child(
            div()
                .flex_none()
                .font_family(mono_font_name())
                .text_size(px(FS_12))
                .text_color(pal.text_muted)
                .whitespace_nowrap()
                .child(format!("{:.1} 条/秒", task.speed)),
        );
    }

    let footer = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(SP_4))
        .w_full()
        .h(px(ICON_BTN_CARD))
        .child(status)
        .child(actions);

    let pct = (task.progress.clamp(0.0, 100.0) / 100.0) as f32;
    let progress = div()
        .absolute()
        .bottom_0()
        .left_0()
        .w_full()
        .h(px(PROGRESS_H))
        .bg(pal.track)
        .child(div().h_full().w(relative(pct)).bg(pal.accent));

    let pal_c = *pal;
    div()
        .id(SharedString::from(format!("task-{}", task.dic_name)))
        .relative()
        .flex()
        .flex_none()
        .flex_col()
        .justify_between()
        .w_full()
        .h(px(CARD_H))
        .px(px(CARD_PAD_X))
        .py(px(CARD_PAD_Y))
        .bg(pal.surface)
        .border_1()
        .border_color(pal.border)
        .rounded(px(R_6))
        .overflow_hidden()
        .hover(move |st| st.border_color(pal_c.border_strong))
        .child(title)
        .child(footer)
        .child(progress)
        .into_any_element()
}
