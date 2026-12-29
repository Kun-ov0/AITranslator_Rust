//! 设置视图（P8）：草稿编辑，应用后写回 Config.json。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, IntoElement, Window, div, px};

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;

use crate::app::{AppRoot, SettingsFlag};
use crate::state::{ParamField, SPEC_CONCURRENCY, SPEC_RETRY_TIMES};
use crate::theme::*;
use crate::ui::widgets::{field_stack, numeric_field, section};

pub fn render(
    root: &mut AppRoot,
    tk: &Tokens,
    _window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let pal = tk.colors;
    let draft = root
        .settings_draft
        .clone()
        .unwrap_or_else(|| root.config.set.clone());
    let retry_on = draft.translate_failed_again;

    // a. 默认模板：每个选择器都是「标签 + 说明在上，下拉框占满整行」。
    let template_rows = div()
        .flex()
        .flex_col()
        .gap(px(SP_12))
        .w_full()
        .child(field_stack(
            &pal,
            "MTool (json文件)",
            Some("新任务处理 MTool 导出的 JSON 文件时默认使用的模板"),
            Select::new(&root.settings_vm.sel_mtool)
                .w_full()
                .h(px(CONTROL_H))
                .placeholder("请选择默认模板"),
        ))
        .child(field_stack(
            &pal,
            "T++ (csv文件夹)",
            Some("新任务处理 Translator++ 导出的 CSV 文件夹时默认使用的模板"),
            Select::new(&root.settings_vm.sel_tpp)
                .w_full()
                .h(px(CONTROL_H))
                .placeholder("请选择默认模板"),
        ))
        .child(field_stack(
            &pal,
            "字幕 (srt文件)",
            Some("新任务处理 SRT 字幕文件时默认使用的模板"),
            Select::new(&root.settings_vm.sel_srt)
                .w_full()
                .h(px(CONTROL_H))
                .placeholder("请选择默认模板"),
        ))
        .child(field_stack(
            &pal,
            "文本 (txt文件)",
            Some("新任务处理 TXT 文本文件时默认使用的模板"),
            Select::new(&root.settings_vm.sel_txt)
                .w_full()
                .h(px(CONTROL_H))
                .placeholder("请选择默认模板"),
        ));
    let sec_tpl = section(&pal, "默认模板", None, template_rows);

    // 并发翻译：标签 + 输入框一行，下方说明可换行。
    let sec_concurrency = section(
        &pal,
        "并发翻译",
        None,
        numeric_field(
            &pal,
            "并发数",
            "同时发出的翻译请求数（1–64）。翻译服务建议 4–8；遇到限流或 429 时请降低并发数。",
            Input::new(&root.settings_vm.concurrency.input)
                .w(px(NUM_INPUT_W))
                .h(px(NUM_INPUT_H)),
        ),
    );

    // b. 自动重翻失败部分
    let retry_row = numeric_field(
        &pal,
        "重翻次数",
        "失败部分最多重新翻译的次数（1–10）。",
        Input::new(&root.settings_vm.retry.input)
            .w(px(NUM_INPUT_W))
            .h(px(NUM_INPUT_H))
            .disabled(!retry_on),
    );
    let sec_retry = section(
        &pal,
        "自动重翻失败部分",
        None,
        div()
            .flex()
            .flex_col()
            .gap(px(SP_8))
            .w_full()
            .child(
                div()
                    .text_size(px(FS_11))
                    .text_color(pal.text_muted)
                    .whitespace_normal()
                    .child("任务完成时若仍有翻译失败部分，不等待合并，直接重新翻译失败部分。"),
            )
            .child(
                Checkbox::new("set-enable-retry")
                    .checked(retry_on)
                    .label("启用自动重翻")
                    .on_change(cx.listener(|this, checked: &bool, _window, cx| {
                        this.set_settings_flag(SettingsFlag::Retry, *checked);
                        cx.notify();
                    })),
            )
            .child(if retry_on {
                retry_row
            } else {
                div().w_full().opacity(0.45).child(retry_row).into_any_element()
            }),
    );

    // c. 自动关机
    let auto_shutdown = section(
        &pal,
        "自动关机",
        None,
        div()
            .flex()
            .flex_col()
            .gap(px(SP_8))
            .w_full()
            .child(
                div()
                    .text_size(px(FS_11))
                    .text_color(pal.text_muted)
                    .whitespace_normal()
                    .child("全部翻译完成后自动关闭电脑，仅此次运行生效。"),
            )
            .child(
                Checkbox::new("set-auto-shutdown")
                    .checked(draft.auto_shutdown)
                    .label("启用自动关机")
                    .on_change(cx.listener(|this, checked: &bool, _window, cx| {
                        this.set_settings_flag(SettingsFlag::AutoShutdown, *checked);
                        cx.notify();
                    })),
            ),
    );

    expect_field(&root.settings_vm.retry, SPEC_RETRY_TIMES);
    expect_field(&root.settings_vm.concurrency, SPEC_CONCURRENCY);

    div()
        .id("settings-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .px(px(SP_12))
        .py(px(SP_12))
        .gap(px(SP_16))
        .overflow_y_scroll()
        .child(sec_tpl)
        .child(sec_concurrency)
        .child(sec_retry)
        .child(auto_shutdown)
        .into_any_element()
}

fn expect_field(_f: &ParamField, _s: crate::state::ParamSpec) {}
