//! 模型加载面板（P10）：底部收起条 + 展开面板（模式、OpenAI / 内置加载器、预设行）。

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, IntoElement, Window, div, px, relative};

use gpui_kit::assets::IconName;
use gpui_kit::component::Disableable;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::select::Select;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::switch::Switch;

use crate::app::AppRoot;
use crate::state::{SPEC_CONTEXT_SIZE, SPEC_GPU_LAYERS, parse_f64};
use crate::theme::*;
use crate::ui::widgets::{BtnKind, field_row, help_tip, ico, icon_btn, text_btn};

const MORE_ICON: IconName = IconName::Settings2;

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
        .left_0()
        .w_full()
        .h(px(MODEL_BAR_H))
        .flex()
        .items_center()
        .justify_center()
        .bg(pal.chrome)
        .border_t_1()
        .border_color(pal.border)
        .text_size(px(FS_12))
        .text_color(pal.text_muted)
        .cursor_pointer()
        .hover(move |st| st.text_color(pal_c.text))
        .child(text)
        .child(
            div()
                .absolute()
                .right(px(SP_12))
                .top_0()
                .h_full()
                .flex()
                .items_center()
                .child(ico(icon, 12.0)),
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

    let mut col = div().flex().flex_col().w_full().gap(px(SP_8));

    // a. 模式
    col = col.child(field_row(
        &pal,
        "模式",
        60.0,
        Select::new(&root.comm_vm.sel_mode)
            .w(px(120.0))
            .h(px(32.0))
            .disabled(mode_disabled),
    ));

    if is_openai {
        // b. OpenAI 区
        let pal_c = pal;
        col = col
            .child(field_row(
                &pal,
                "请求地址",
                60.0,
                Input::new(&root.comm_vm.server_url)
                    .w_full()
                    .h(px(30.0))
                    .disabled(openai_disabled),
            ))
            .child(field_row(
                &pal,
                "API密钥",
                60.0,
                Input::new(&root.comm_vm.api_key)
                    .w_full()
                    .h(px(30.0))
                    .disabled(openai_disabled),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SP_6))
                    .w_full()
                    .h(px(22.0))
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
                        "翻译时自动按模型/服务商追加关闭思考参数（如 thinking.type=disabled、enable_thinking=false），省 token 并加快响应；DeepSeek reasoner/R1 等强制思考模型除外",
                    )),
            )
            .child(field_row(
                &pal,
                "模型",
                60.0,
                Input::new(&root.comm_vm.model)
                    .w_full()
                    .h(px(30.0))
                    .disabled(openai_disabled),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(SP_4))
                    .w_full()
                    .child(
                        div()
                            .text_size(px(FS_12))
                            .text_color(pal.text)
                            .child("额外参数"),
                    )
                    .child(
                        Textarea::new(&root.comm_vm.extra)
                            .w_full()
                            .h(px(64.0))
                            .p(px(SP_6))
                            .font_family(mono_font_name())
                            .text_size(px(FS_12))
                            .disabled(openai_disabled),
                    ),
            );
        let _ = pal_c;
    } else {
        // c. 内置区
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
            .h(px(30.0))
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
            .child(ico(IconName::FolderOpen, 14.0))
            .child(
                div()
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
        col = col.child(model_btn);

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

        // 对话格式行
        let view_btn = icon_btn(
            &pal,
            "comm-instruct-view",
            IconName::Eye,
            24.0,
            14.0,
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
            24.0,
            14.0,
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
            24.0,
            14.0,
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
                .items_center()
                .gap(px(SP_6))
                .w_full()
                .child(
                    div()
                        .flex_none()
                        .w(px(60.0))
                        .text_size(px(FS_12))
                        .text_color(pal.text)
                        .child("对话格式"),
                )
                .child(
                    div().flex_1().min_w(px(0.0)).child(
                        Select::new(&root.comm_vm.sel_instruct)
                            .w_full()
                            .h(px(30.0))
                            .disabled(builtin_fields_disabled),
                    ),
                )
                .child(view_btn)
                .child(file_btn)
                .child(folder_btn),
        );

        // 两列滑杆组
        let gpu = &root.comm_vm.gpu;
        let ctxf = &root.comm_vm.ctx;
        let disabled = loaded || loading;
        col = col.child(
            div()
                .flex()
                .gap(px(SP_8))
                .w_full()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(SP_4))
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .text_size(px(FS_11))
                                .text_color(pal.text_muted)
                                .child("GPU Layer Count"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(SP_6))
                                .w_full()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(Slider::new(&gpu.slider).disabled(disabled)),
                                )
                                .child(
                                    Input::new(&gpu.input)
                                        .w(px(44.0))
                                        .h(px(24.0))
                                        .disabled(disabled),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(SP_4))
                        .flex_1()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .text_size(px(FS_11))
                                .text_color(pal.text_muted)
                                .child("Context Size"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(SP_6))
                                .w_full()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(Slider::new(&ctxf.slider).disabled(disabled)),
                                )
                                .child(
                                    Input::new(&ctxf.input)
                                        .w(px(44.0))
                                        .h(px(24.0))
                                        .disabled(disabled),
                                ),
                        ),
                ),
        );

        // 动作行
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
                28.0,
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
                28.0,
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
            28.0,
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
                .items_center()
                .justify_between()
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(SP_8))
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

    // d. 预设行
    if !has_running && !manual_busy && !loaded && !loading {
        let has_sel = root.comm_preset.is_some();
        let preset_select = div().w(px(185.0)).child(
            Select::new(&root.comm_vm.sel_preset)
                .w(px(185.0))
                .h(px(25.0))
                .disabled(false),
        );
        let plus = icon_btn(
            &pal,
            "preset-new",
            IconName::Plus,
            25.0,
            14.0,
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
            25.0,
            14.0,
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
            25.0,
            14.0,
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
            25.0,
            14.0,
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
                .items_center()
                .gap(px(SP_2))
                .w_full()
                .child(preset_select)
                .child(plus)
                .child(rename)
                .child(delete)
                .child(save)
                .child(default_btn),
        );
    }

    let mut panel = div()
        .id("model-panel")
        .absolute()
        .bottom(px(MODEL_BAR_H))
        .left_0()
        .w_full()
        .px(px(SP_12))
        .pt(px(SP_12))
        .pb(px(SP_12))
        .flex()
        .flex_col()
        .bg(pal.raised)
        .border_t_1()
        .border_color(pal.border)
        .rounded_t(px(R_8))
        .shadow_lg()
        .occlude()
        .child(col);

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
        .w(px(80.0))
        .h(px(25.0))
        .rounded(px(R_6))
        .border_1()
        .border_color(pal.border)
        .text_size(px(FS_11))
        .text_color(if disabled {
            pal.text_disabled
        } else {
            pal.text
        })
        .child(ico(IconName::Flag, 12.0))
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

#[allow(dead_code)]
fn _keep(v: Option<f64>) -> Option<f64> {
    v.and_then(|x| SPEC_GPU_LAYERS.clamp(x).into())
        .or_else(|| parse_f64("0"))
        .map(|v| SPEC_CONTEXT_SIZE.clamp(v))
}
