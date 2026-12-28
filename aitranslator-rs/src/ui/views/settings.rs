//! 设置视图（P8）：草稿编辑，应用后写回 Config.json。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, IntoElement, Window, div, px};

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::slider::Slider;

use crate::app::{AppRoot, SettingsFlag};
use crate::state::{ParamField, SPEC_CONCURRENCY, SPEC_RETRY_TIMES};
use crate::theme::*;
use crate::ui::widgets::{field_row, help_tip, section};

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

    // a. 默认模板
    let template_rows = div()
        .flex()
        .flex_col()
        .gap(px(SP_8))
        .w_full()
        .child(field_row(
            &pal,
            "MTool (json文件)",
            120.0,
            Select::new(&root.settings_vm.sel_mtool)
                .w_full()
                .h(px(32.0)),
        ))
        .child(field_row(
            &pal,
            "T++ (csv文件夹)",
            120.0,
            Select::new(&root.settings_vm.sel_tpp).w_full().h(px(32.0)),
        ))
        .child(field_row(
            &pal,
            "字幕 (srt文件)",
            120.0,
            Select::new(&root.settings_vm.sel_srt).w_full().h(px(32.0)),
        ))
        .child(field_row(
            &pal,
            "文本 (txt文件)",
            120.0,
            Select::new(&root.settings_vm.sel_txt).w_full().h(px(32.0)),
        ));
    let sec_tpl = section(
        &pal,
        "默认模板",
        Some((
            "set-help-template",
            "当您新建对应类型的任务时，会使用您选择的默认模板参数",
        )),
        template_rows,
    );

    // 并发翻译
    let concurrency_row = div()
        .flex()
        .items_center()
        .gap(px(SP_8))
        .w_full()
        .child(
            div()
                .flex_none()
                .w(px(120.0))
                .text_size(px(FS_12))
                .text_color(pal.text)
                .child("并发数"),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(Slider::new(&root.settings_vm.concurrency.slider)),
        )
        .child(
            Input::new(&root.settings_vm.concurrency.input)
                .w(px(44.0))
                .h(px(24.0)),
        );
    let sec_concurrency = section(
        &pal,
        "并发翻译",
        Some((
            "set-help-concurrency",
            "同时发出的翻译任务数（1–64）。LLM 建议 4–8；遇到限流/429 请降低并发数",
        )),
        concurrency_row,
    );

    // b. 自动重翻失败部分
    let retry_title = div()
        .flex()
        .items_center()
        .gap(px(SP_8))
        .child(
            div()
                .text_size(px(FS_12))
                .text_color(pal.text_muted)
                .child("自动重翻失败部分"),
        )
        .child(
            Checkbox::new("set-enable-retry")
                .checked(retry_on)
                .label("自动重翻失败部分")
                .on_change(cx.listener(|this, checked: &bool, _window, cx| {
                    this.set_settings_flag(SettingsFlag::Retry, *checked);
                    cx.notify();
                })),
        )
        .child(help_tip(
            &pal,
            "set-help-retry",
            "当翻译任务完成时存在翻译失败部分，不等待合并，而是将翻译失败的部分进行重新翻译",
        ));
    let retry_row = div()
        .flex()
        .items_center()
        .gap(px(SP_8))
        .w_full()
        .child(
            div()
                .flex_none()
                .w(px(120.0))
                .text_size(px(FS_12))
                .text_color(pal.text)
                .child("重翻次数"),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(Slider::new(&root.settings_vm.retry.slider).disabled(!retry_on)),
        )
        .child(
            Input::new(&root.settings_vm.retry.input)
                .w(px(44.0))
                .h(px(24.0))
                .disabled(!retry_on),
        );
    let sec_retry = div()
        .flex()
        .flex_col()
        .gap(px(SP_8))
        .w_full()
        .child(retry_title)
        .child(if retry_on {
            retry_row
        } else {
            retry_row.opacity(0.45)
        });

    // c. 自动关机
    let auto_shutdown = div().flex().items_center().w_full().child(
        Checkbox::new("set-auto-shutdown")
            .checked(draft.auto_shutdown)
            .label("全部翻译完成自动关闭电脑 (仅此次翻译生效)")
            .on_change(cx.listener(|this, checked: &bool, _window, cx| {
                this.set_settings_flag(SettingsFlag::AutoShutdown, *checked);
                cx.notify();
            })),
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
