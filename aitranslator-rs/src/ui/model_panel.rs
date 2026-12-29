//! 模型加载面板（P10）：底部信息条 + 展开面板（接口类型、OpenAI / 内置加载器、预设行）。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, IntoElement, Window, div, px, relative};

use gpui_kit::assets::IconName;
use gpui_kit::component::Disableable;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::Select;
use gpui_kit::component::switch::Switch;

use crate::app::AppRoot;
use crate::state::{MODE_BUILTIN, MODE_OPENAI};
use crate::theme::*;
use crate::ui::widgets::{
    BtnKind, choice_btn, field_stack, help_tip, ico, icon_btn, numeric_field, text_btn,
};

const MORE_ICON: IconName = IconName::Settings2;
const PRESET_SELECT_MIN_W: f32 = 180.0;

pub fn render_model_bar(
    root: &AppRoot,
    tk: &Tokens,
    _window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let pal = tk.colors;
    let pal_c = pal;
    let text = root.model_bar_text();
    let icon = if root.show_model_panel {
        IconName::ChevronDown
    } else {
        IconName::ChevronUp
    };
    div()
        .id("model-bar")
        .absolute()
        .bottom_0()
        .left(px(RAIL_W))
        .right_0()
        .h(px(MODEL_BAR_H))
        .flex()
        .items_center()
        .justify_center()
        .bg(pal.chrome)
        .border_t_1()
        .border_color(pal.border)
        .text_size(px(FS_11))
        .line_height(px(MODEL_BAR_LINE_H))
        .text_color(pal.text_muted)
        .cursor_pointer()
        .hover(move |st| st.text_color(pal_c.text))
        .child(
            // 模型 / 模板信息过长时允许在两行内换行，不截断。
            div()
                .flex_1()
                .min_w(px(0.0))
                .px(px(SP_24))
                .text_center()
                .whitespace_normal()
                .overflow_hidden()
                .child(text),
        )
        .child(
            div()
                .absolute()
                .right(px(SP_12))
                .top_0()
                .h_full()
                .flex()
                .items_center()
                .child(ico(icon, MODEL_BAR_ICON)),
        )
        .on_click(cx.listener(|this, _, _window, cx| {
            this.show_model_panel = !this.show_model_panel;
            this.show_new_menu = false;
            cx.notify();
        }))
        .into_any_element()
}

pub fn render_panel(
    root: &mut AppRoot,
    tk: &Tokens,
    _window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let pal = tk.colors;
    let has_running = root.has_running_task();
    let manual_busy = root.manual.busy;
    let loaded = root.comm_loaded;
    let loading = root.comm_loading;
    let is_openai = matches!(
        root.comm_current.communicator_type,
        crate::core::config::CommunicatorType::OpenAi
    );
    let mode_disabled = loaded || loading || has_running || manual_busy;
    let openai_disabled = has_running || manual_busy;
    let builtin_fields_disabled = loaded || loading;

    let mut col = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(SP_8));

    // a. 接口类型：两个可换行的分段按钮。
    col = col.child(field_stack(
        &pal,
        "接口类型",
        Some("选择本地内置加载器，或使用 OpenAI 兼容接口。"),
        div()
            .flex()
            .flex_wrap()
            .gap(px(SP_6))
            .w_full()
            .child(choice_btn(
                &pal,
                "comm-mode-builtin",
                MODE_BUILTIN,
                !is_openai,
                mode_disabled,
                cx.listener(|this, _, window, cx| {
                    this.set_comm_mode(MODE_BUILTIN, window, cx);
                    cx.notify();
                }),
            ))
            .child(choice_btn(
                &pal,
                "comm-mode-openai",
                MODE_OPENAI,
                is_openai,
                mode_disabled,
                cx.listener(|this, _, window, cx| {
                    this.set_comm_mode(MODE_OPENAI, window, cx);
                    cx.notify();
                }),
            )),
    ));

    if is_openai {
        // b. OpenAI 区：全部纵向字段，标签和说明在上、输入框占满整行。
        col = col
            .child(field_stack(
                &pal,
                "请求地址",
                Some("OpenAI 兼容接口的 Base URL，例如 http://127.0.0.1:5000/v1。"),
                Input::new(&root.comm_vm.server_url)
                    .w_full()
                    .h(px(CONTROL_H))
                    .disabled(openai_disabled),
            ))
            .child(field_stack(
                &pal,
                "API 密钥",
                Some("可选；以 Bearer 方式随请求发送，本地服务可留空。"),
                Input::new(&root.comm_vm.api_key)
                    .w_full()
                    .h(px(CONTROL_H))
                    .disabled(openai_disabled),
            ))
            .child(field_stack(
                &pal,
                "关闭思考模式",
                Some("翻译时按模型/服务商自动追加关闭思考参数（thinking.type=disabled、enable_thinking=false 等），省 Token 并加快响应；DeepSeek reasoner/R1 等强制思考模型除外。"),
                div()
                    .flex()
                    .items_center()
                    .gap(px(SP_6))
                    .w_full()
                    .child(
                        Switch::new("comm-disable-thinking")
                            .checked(root.comm.disable_thinking)
                            .disabled(openai_disabled)
                            .on_click(cx.listener(|this, checked: &bool, _window, cx| {
                                this.set_disable_thinking(*checked, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(FS_12))
                            .text_color(pal.text_muted)
                            .child("自动关闭思考模式"),
                    )
                    .child(help_tip(
                        &pal,
                        "comm-help-disable-thinking",
                        "翻译时自动按模型/服务商追加关闭思考参数，省 token 并加快响应；DeepSeek reasoner/R1 等强制思考模型除外。",
                    )),
            ))
            .child(field_stack(
                &pal,
                "模型",
                Some("服务端模型名称，例如 gpt-4o-mini、deepseek-chat 或 qwen-plus。"),
                Input::new(&root.comm_vm.model)
                    .w_full()
                    .h(px(CONTROL_H))
                    .disabled(openai_disabled),
            ))
            .child(field_stack(
                &pal,
                "额外参数",
                Some("JSON 对象，合并进请求体顶层，用于填写厂商特有字段。"),
                Textarea::new(&root.comm_vm.extra)
                    .w_full()
                    .h(px(PROMPT_AREA_H))
                    .p(px(SP_6))
                    .font_family(mono_font_name())
                    .text_size(px(FS_12))
                    .disabled(openai_disabled),
            ));
    } else {
        // c. 内置区：模型路径、对话格式、GPU 层数、上下文长度全部纵向排列。
        let model_name = std::path::Path::new(&root.comm.model_path)
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| "选择模型文件".into());
        let file_disabled = loaded || loading;
        let mut model_btn = div()
            .id("comm-model-file")
            .flex()
            .items_center()
            .justify_center()
            .gap(px(SP_6))
            .w_full()
            .h(px(CONTROL_H))
            .px(px(SP_8))
            .rounded(px(R_6))
            .border_1()
            .border_color(pal.border)
            .text_size(px(FS_12))
            .text_color(if file_disabled {
                pal.text_disabled
            } else {
                pal.text
            })
            .child(ico(IconName::FolderOpen, CARD_ICON))
            .child(
                div()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(model_name),
            );
        if !file_disabled {
            let pal_c = pal;
            model_btn = model_btn
                .cursor_pointer()
                .hover(move |st| st.bg(pal_c.overlay_hover).border_color(pal_c.border_strong))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.pick_model_file(window, cx);
                    cx.notify();
                }));
        }
        col = col.child(field_stack(
            &pal,
            "模型路径",
            Some("选择本地 GGUF 模型文件；加载后模型路径不可修改。"),
            model_btn,
        ));

        if loading || loaded {
            let pct = root.comm_progress.clamp(0.0, 100.0) / 100.0;
            col = col.child(
                div()
                    .w_full()
                    .h(px(PROGRESS_H))
                    .rounded(px(R_4))
                    .bg(pal.track)
                    .overflow_hidden()
                    .child(div().h_full().w(relative(pct)).bg(pal.accent)),
            );
        }

        // 对话格式：标签 + 说明在上，动作在标题行右侧，下拉框占满整行。
        let view_btn = icon_btn(
            &pal,
            "comm-instruct-view",
            IconName::Eye,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("查看"),
            builtin_fields_disabled,
            false,
            cx.listener(|this, _, window, cx| {
                this.view_instruct_template(window, cx);
                cx.notify();
            }),
        );
        let file_btn = icon_btn(
            &pal,
            "comm-instruct-file",
            IconName::FileText,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("打开文件"),
            builtin_fields_disabled,
            false,
            cx.listener(|this, _, window, cx| {
                this.open_instruct_file(window, cx);
                cx.notify();
            }),
        );
        let folder_btn = icon_btn(
            &pal,
            "comm-instruct-folder",
            IconName::FolderOpen,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("打开文件夹"),
            builtin_fields_disabled,
            false,
            cx.listener(|this, _, _window, cx| {
                this.open_instruct_folder();
                cx.notify();
            }),
        );
        col = col.child(
            div()
                .flex()
                .flex_col()
                .gap(px(SP_4))
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(SP_4))
                        .w_full()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(FS_12))
                                .text_color(pal.text)
                                .child("对话格式"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap(px(SP_2))
                                .child(view_btn)
                                .child(file_btn)
                                .child(folder_btn),
                        ),
                )
                .child(
                    div()
                        .text_size(px(FS_11))
                        .text_color(pal.text_muted)
                        .whitespace_normal()
                        .child("选择模型使用的对话模板；可查看或打开模板文件与文件夹。"),
                )
                .child(
                    Select::new(&root.comm_vm.sel_instruct)
                        .w_full()
                        .h(px(CONTROL_H))
                        .placeholder("请选择对话格式")
                        .disabled(builtin_fields_disabled),
                ),
        );

        // 单列数值项：标签 + 输入框一行，说明在下方。
        let gpu = &root.comm_vm.gpu;
        let ctxf = &root.comm_vm.ctx;
        let disabled = loaded || loading;
        col = col
            .child(numeric_field(
                &pal,
                "GPU 层数",
                "offload 到显卡的模型层数（0–50）。0 表示全部由 CPU 推理，越大越快但更占显存。",
                Input::new(&gpu.input)
                    .w(px(NUM_INPUT_W))
                    .h(px(NUM_INPUT_H))
                    .disabled(disabled),
            ))
            .child(numeric_field(
                &pal,
                "上下文长度",
                "单次请求的上下文窗口（512–16384）。越大越占显存，按模型能力与显存选择。",
                Input::new(&ctxf.input)
                    .w(px(NUM_INPUT_W))
                    .h(px(NUM_INPUT_H))
                    .disabled(disabled),
            ));

        // 动作行：窄屏可换行。
        let (load_label, load_primary, load_disabled) = if loading {
            ("取消加载", false, false)
        } else if loaded {
            ("卸载模型", false, has_running || manual_busy)
        } else {
            ("加载模型", true, has_running || manual_busy)
        };
        let load_btn = if load_primary {
            text_btn(
                &pal,
                "comm-load",
                load_label,
                None,
                120.0,
                HEADER_BTN_H,
                BtnKind::Primary,
                load_disabled,
                false,
                None,
                cx.listener(|this, _, window, cx| {
                    this.toggle_load_model(window, cx);
                    cx.notify();
                }),
            )
        } else {
            text_btn(
                &pal,
                "comm-load",
                load_label,
                None,
                120.0,
                HEADER_BTN_H,
                BtnKind::Outline,
                load_disabled,
                false,
                None,
                cx.listener(|this, _, window, cx| {
                    this.toggle_load_model(window, cx);
                    cx.notify();
                }),
            )
        };
        let auto_on = root.comm.auto_load_model;
        let auto_label = if auto_on {
            "自动加载"
        } else {
            "手动加载"
        };
        let state_btn = text_btn(
            &pal,
            "comm-more",
            "更多",
            Some(MORE_ICON),
            72.0,
            HEADER_BTN_H,
            BtnKind::Outline,
            false,
            false,
            None,
            cx.listener(|this, _, window, cx| {
                this.open_more_llama_dialog(window, cx);
                cx.notify();
            }),
        );
        col = col.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(SP_8))
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SP_6))
                        .child(state_btn)
                        .child(load_btn),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SP_6))
                        .child(
                            Switch::new("comm-auto-load")
                                .checked(auto_on)
                                .disabled(loading)
                                .on_click(cx.listener(|this, checked: &bool, _window, cx| {
                                    this.toggle_auto_load(*checked, cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .text_size(px(FS_12))
                                .text_color(pal.text_muted)
                                .child(auto_label),
                        )
                        .child(help_tip(
                            &pal,
                            "comm-help-auto",
                            "是否在程序启动时自动加载模型",
                        )),
                ),
        );
    }

    // d. 预设行：标签在上，选择器自适应宽度，操作按钮可换行。
    if !has_running && !manual_busy && !loaded && !loading {
        let has_sel = root.comm_preset.is_some();
        let preset_select = div().flex_1().min_w(px(PRESET_SELECT_MIN_W)).child(
            Select::new(&root.comm_vm.sel_preset)
                .w_full()
                .h(px(CONTROL_H))
                .placeholder("请选择预设")
                .disabled(false),
        );
        let plus = icon_btn(
            &pal,
            "preset-new",
            IconName::Plus,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("新建"),
            false,
            false,
            cx.listener(|this, _, window, cx| {
                this.open_set_comm_name_dialog(
                    crate::ui::dialogs::CommNameMode::Create,
                    window,
                    cx,
                );
                cx.notify();
            }),
        );
        let rename = icon_btn(
            &pal,
            "preset-rename",
            IconName::PenLine,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("重命名"),
            !has_sel,
            false,
            cx.listener(|this, _, window, cx| {
                if let Some(name) = this.comm_preset.clone() {
                    this.open_set_comm_name_dialog(
                        crate::ui::dialogs::CommNameMode::Rename(name),
                        window,
                        cx,
                    );
                }
                cx.notify();
            }),
        );
        let delete = icon_btn(
            &pal,
            "preset-delete",
            IconName::Trash,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("删除"),
            !has_sel,
            false,
            cx.listener(|this, _, window, cx| {
                this.open_delete_comm_confirm(window, cx);
                cx.notify();
            }),
        );
        let save = icon_btn(
            &pal,
            "preset-save",
            IconName::Save,
            ICON_BTN_CARD,
            CARD_ICON,
            Some("保存"),
            !has_sel,
            false,
            cx.listener(|this, _, window, cx| {
                this.save_comm_preset(window, cx);
                cx.notify();
            }),
        );
        let flag_tip = "将当前选中的加载器配置模板设置为默认模板，软件启动时自动选择此模板";
        let default_btn = default_preset_btn(
            &pal,
            !has_sel,
            flag_tip,
            cx.listener(|this, _, window, cx| {
                this.set_default_comm_preset(window, cx);
                cx.notify();
            }),
        );
        col = col.child(
            div()
                .flex()
                .flex_col()
                .gap(px(SP_4))
                .w_full()
                .child(
                    div()
                        .text_size(px(FS_12))
                        .text_color(pal.text)
                        .child("加载器预设"),
                )
                .child(
                    div()
                        .text_size(px(FS_11))
                        .text_color(pal.text_muted)
                        .whitespace_normal()
                        .child("切换、保存或删除加载器预设；「设为默认」会在下次启动时自动选中。"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(SP_6))
                        .w_full()
                        .child(preset_select)
                        .child(plus)
                        .child(rename)
                        .child(delete)
                        .child(save)
                        .child(default_btn),
                ),
        );
    }

    let scroll = div()
        .id("model-panel-scroll")
        .flex()
        .flex_col()
        .w_full()
        .min_h(px(0.0))
        .max_h(px(MODEL_PANEL_MAX_H))
        .overflow_y_scroll()
        .track_scroll(&root.model_scroll)
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .px(px(SP_12))
                .py(px(SP_8))
                .child(col),
        );

    let mut panel = div()
        .id("model-panel")
        .absolute()
        .bottom(px(MODEL_BAR_H))
        .left(px(RAIL_W))
        .right_0()
        .flex()
        .flex_col()
        .bg(pal.raised)
        .border_t_1()
        .border_color(pal.border)
        .rounded(px(R_8))
        .shadow_lg()
        .occlude()
        .child(scroll);

    if let Some(overlay) = &root.comm_overlay {
        panel = panel.relative().child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(pal.scrim)
                .occlude()
                .child(
                    div()
                        .text_size(px(FS_15))
                        .text_color(pal.text)
                        .child(overlay.clone()),
                ),
        );
    }
    panel.into_any_element()
}

fn default_preset_btn(
    pal: &Palette,
    disabled: bool,
    tip: &'static str,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    use gpui_kit::component::tooltip::Tooltip;
    let pal_c = *pal;
    let tip: gpui_kit::SharedString = tip.into();
    let mut b = div()
        .id("preset-default")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(SP_4))
        .w(px(PRESET_DEFAULT_W))
        .h(px(HEADER_BTN_H))
        .rounded(px(R_6))
        .border_1()
        .border_color(pal.border)
        .text_size(px(FS_11))
        .text_color(if disabled {
            pal.text_disabled
        } else {
            pal.text
        })
        .child(ico(IconName::Flag, INLINE_ICON))
        .child("设为默认")
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx));
    if !disabled {
        b = b
            .cursor_pointer()
            .hover(move |st| st.bg(pal_c.overlay_hover).border_color(pal_c.border_strong))
            .on_click(on_click);
    }
    b.into_any_element()
}

