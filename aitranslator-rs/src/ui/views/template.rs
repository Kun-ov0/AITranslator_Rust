//! 模板视图（P9）：上下文记忆、规则模板、三组生成参数（竖版单列）。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, IntoElement, Window, div, px};

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::{SearchableVec, Select, SelectState};

use crate::app::AppRoot;
use crate::core::config::TemplateKind;
use crate::state::{ParamGroupId, ParamKey, ParamsGroupVm};
use crate::theme::*;
use crate::ui::widgets::{field_stack, help_tip, icon_btn, numeric_field, section};

pub fn render(
    root: &mut AppRoot,
    tk: &Tokens,
    _window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let pal = tk.colors;

    // a. 上下文记忆：标签 + 输入框一行，说明在下方。
    let sec_history = section(
        &pal,
        "上下文记忆",
        None,
        numeric_field(
            &pal,
            "记忆条数",
            "翻译时把之前若干条译文一并发送给模型，提升上下文一致性，但会增加耗时与 Token 消耗（0–50）。",
            Input::new(&root.template_vm.history.input)
                .w(px(NUM_INPUT_W))
                .h(px(NUM_INPUT_H)),
        ),
    );

    // b. 规则模板
    let dic_select = field_stack(
        &pal,
        "规则模板组",
        Some("选择一套规则模板后，下方四项分别使用该组内的对应规则。"),
        Select::new(&root.template_vm.sel_dic)
            .w_full()
            .h(px(CONTROL_H))
            .placeholder("请选择规则模板组"),
    );

    let prompt_actions = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(SP_2))
        .child(rule_icon_btn(
            &pal,
            "tpl-prompt-file",
            IconName::FileText,
            "打开文件",
            cx.listener(|this, _, window, cx| {
                this.open_rule_file(TemplateKind::Prompt, window, cx);
                cx.notify();
            }),
        ))
        .child(rule_icon_btn(
            &pal,
            "tpl-prompt-folder",
            IconName::FolderOpen,
            "打开文件夹",
            cx.listener(|this, _, window, cx| {
                this.open_rule_folder(TemplateKind::Prompt, window, cx);
                cx.notify();
            }),
        ));
    let replace_actions = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(SP_2))
        .child(rule_icon_btn(
            &pal,
            "tpl-replace-file",
            IconName::FileText,
            "打开文件",
            cx.listener(|this, _, window, cx| {
                this.open_rule_file(TemplateKind::Replace, window, cx);
                cx.notify();
            }),
        ))
        .child(rule_icon_btn(
            &pal,
            "tpl-replace-folder",
            IconName::FolderOpen,
            "打开文件夹",
            cx.listener(|this, _, window, cx| {
                this.open_rule_folder(TemplateKind::Replace, window, cx);
                cx.notify();
            }),
        ));
    let clean_actions = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(SP_2))
        .child(rule_icon_btn(
            &pal,
            "tpl-clean-test",
            IconName::FlaskConical,
            "测试",
            cx.listener(|this, _, window, cx| {
                this.open_test_clean_dialog(window, cx);
                cx.notify();
            }),
        ))
        .child(rule_icon_btn(
            &pal,
            "tpl-clean-file",
            IconName::FileText,
            "打开文件",
            cx.listener(|this, _, window, cx| {
                this.open_rule_file(TemplateKind::Clean, window, cx);
                cx.notify();
            }),
        ))
        .child(rule_icon_btn(
            &pal,
            "tpl-clean-folder",
            IconName::FolderOpen,
            "打开文件夹",
            cx.listener(|this, _, window, cx| {
                this.open_rule_folder(TemplateKind::Clean, window, cx);
                cx.notify();
            }),
        ));
    let verify_actions = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(SP_2))
        .child(rule_icon_btn(
            &pal,
            "tpl-verify-test",
            IconName::FlaskConical,
            "测试",
            cx.listener(|this, _, window, cx| {
                this.open_test_verify_dialog(window, cx);
                cx.notify();
            }),
        ))
        .child(rule_icon_btn(
            &pal,
            "tpl-verify-file",
            IconName::FileText,
            "打开文件",
            cx.listener(|this, _, window, cx| {
                this.open_rule_file(TemplateKind::Verification, window, cx);
                cx.notify();
            }),
        ))
        .child(rule_icon_btn(
            &pal,
            "tpl-verify-folder",
            IconName::FolderOpen,
            "打开文件夹",
            cx.listener(|this, _, window, cx| {
                this.open_rule_folder(TemplateKind::Verification, window, cx);
                cx.notify();
            }),
        ));

    // 窄屏单列：不再使用 2 列网格。
    let rules = div()
        .flex()
        .flex_col()
        .gap(px(SP_12))
        .w_full()
        .child(rule_cell(
            &pal,
            "提示词",
            "tpl-help-prompt",
            "用于生成和模型的对话。不同的提示词会导致模型输出不同的结果。",
            &root.template_vm.sel_prompt,
            prompt_actions,
        ))
        .child(rule_cell(
            &pal,
            "名词替换",
            "tpl-help-replace",
            "翻译时将部分名词替换成你想要的。修改替换词不会对已经被翻译的文本生效。",
            &root.template_vm.sel_replace,
            replace_actions,
        ))
        .child(rule_cell(
            &pal,
            "清理校验",
            "tpl-help-clean",
            "用于校验句子是否需要被清理、不需要翻译。清理只在最开始翻译时进行一次，并将结果保存到「清理后的数据」中。",
            &root.template_vm.sel_clean,
            clean_actions,
        ))
        .child(rule_cell(
            &pal,
            "结果校验",
            "tpl-help-verify",
            "用于校验句子是否翻译成功。修改结果校验规则不会对已经被翻译的文本生效。",
            &root.template_vm.sel_verify,
            verify_actions,
        ));

    let sec_rules = section(
        &pal,
        "规则模板",
        None,
        div()
            .flex()
            .flex_col()
            .gap(px(SP_12))
            .w_full()
            .child(dic_select)
            .child(rules),
    );

    // c/d/e 参数组
    let sec_first_mult = section(
        &pal,
        "合并翻译",
        None,
        param_group(&pal, &root.template_vm.groups[0]),
    );
    let sec_first_single = section(
        &pal,
        "逐句翻译",
        None,
        param_group(&pal, &root.template_vm.groups[1]),
    );
    let sec_retry = section(
        &pal,
        "重试翻译",
        None,
        param_group(&pal, &root.template_vm.groups[2]),
    );

    let _ = (ParamGroupId::FirstMult, ParamKey::MaxTokens);

    div()
        .id("template-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .px(px(SP_12))
        .py(px(SP_12))
        .gap(px(SP_16))
        .overflow_y_scroll()
        .child(sec_history)
        .child(sec_rules)
        .child(sec_first_mult)
        .child(sec_first_single)
        .child(sec_retry)
        .into_any_element()
}

fn rule_icon_btn(
    pal: &Palette,
    id: &'static str,
    icon: IconName,
    tip: &'static str,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    icon_btn(pal, id, icon, ICON_BTN_CARD, CARD_ICON, Some(tip), false, false, on_click)
}

fn rule_cell(
    pal: &Palette,
    label: &'static str,
    help_id: &'static str,
    help_text: &'static str,
    state: &gpui_kit::Entity<SelectState<SearchableVec<String>>>,
    actions: impl IntoElement,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(SP_4))
        .w_full()
        .min_w(px(0.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(SP_4))
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .items_center()
                        .gap(px(SP_2))
                        .child(
                            div()
                                .text_size(px(FS_12))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(pal.text)
                                .whitespace_normal()
                                .child(label),
                        )
                        .child(help_tip(pal, help_id, help_text)),
                )
                .child(actions),
        )
        .child(
            div()
                .text_size(px(FS_11))
                .text_color(pal.text_muted)
                .whitespace_normal()
                .child(help_text),
        )
        .child(
            Select::new(state)
                .w_full()
                .h(px(CONTROL_H))
                .placeholder("请选择规则模板"),
        )
        .into_any_element()
}

pub fn param_group(pal: &Palette, vm: &ParamsGroupVm) -> AnyElement {
    let keys = [
        ParamKey::MaxTokens,
        ParamKey::Temperature,
        ParamKey::FrequencyPenalty,
        ParamKey::PresencePenalty,
        ParamKey::TopP,
    ];
    let mut col = div().flex().flex_col().gap(px(SP_12)).w_full();
    for key in keys {
        col = col.child(param_cell(pal, key.label(), key.help(), vm.field(key)));
    }
    col.child(field_stack(
        pal,
        "终结符",
        Some("每行一个终止符，模型生成到这些字符串时立即停止。"),
        Textarea::new(&vm.stops)
            .w_full()
            .h(px(PROMPT_AREA_H))
            .p(px(SP_6))
            .text_size(px(FS_12)),
    ))
    .into_any_element()
}

fn param_cell(pal: &Palette, label: &'static str, desc: &'static str, field: &crate::state::ParamField) -> AnyElement {
    numeric_field(
        pal,
        label,
        desc,
        Input::new(&field.input)
            .w(px(NUM_INPUT_W))
            .h(px(NUM_INPUT_H)),
    )
}

