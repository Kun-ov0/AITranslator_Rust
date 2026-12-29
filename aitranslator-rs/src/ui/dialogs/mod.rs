//! 弹窗体系（P11）：同一窗口内的模态 Dialog。
//!
//! 10 个对话框：消息、确认清除、软件声明、检查更新、任务设置、手动翻译设置、
//! 更多配置、设置名称、清理规则测试、结果校验测试。

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Entity, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, ParentElement, SharedString, Window, div, px,
};

use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState, Textarea};
use gpui_kit::component::select::{SearchableVec, Select, SelectState};

use crate::app::AppRoot;
use crate::core::paths;
use crate::engine::rules::{CleanRule, VerifyRule};
use crate::theme::*;
use crate::ui::widgets::{BtnKind, field_stack, help_tip, icon_btn, text_btn};

type Callback = Box<dyn FnMut(&mut Window, &mut App)>;

const DLG_BTN_W: f32 = DIALOG_BTN_W;
const DLG_BTN_H: f32 = DIALOG_BTN_H;

/// 对话框正文统一限高并内部滚动，避免竖版窗口下超出可视区域。
fn scroll_body(id: &'static str, content: impl IntoElement) -> AnyElement {
    div()
        .id(id)
        .w_full()
        .min_w(px(0.0))
        .max_h(px(DIALOG_CONTENT_MAX_H))
        .overflow_y_scroll()
        .child(content)
        .into_any_element()
}

fn dlg_btn(
    pal: &Palette,
    id: &'static str,
    label: impl Into<SharedString>,
    kind: BtnKind,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    text_btn(
        pal, id, label, None, DLG_BTN_W, DLG_BTN_H, kind, disabled, false, None, on_click,
    )
}

fn footer(pal: &Palette, children: Vec<AnyElement>) -> AnyElement {
    let mut row = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(SP_8))
        .w_full();
    for c in children {
        row = row.child(c);
    }
    let _ = pal;
    row.into_any_element()
}

fn is_enter(ev: &KeyDownEvent) -> bool {
    (ev.keystroke.key == "enter" || ev.keystroke.key == "return")
        && !ev.keystroke.modifiers.control
        && !ev.keystroke.modifiers.alt
        && !ev.keystroke.modifiers.platform
        && !ev.keystroke.modifiers.shift
}

// ═════════════════════════════ 1. 消息 ═════════════════════════════

struct MessageView {
    body: SharedString,
    single: bool,
    confirm_label: &'static str,
    cancel_label: &'static str,
    on_confirm: Option<Callback>,
    on_cancel: Option<Callback>,
    focus: FocusHandle,
}

impl MessageView {
    fn confirm(&mut self, window: &mut Window, cx: &mut App) {
        window.close_dialog(cx);
        if let Some(mut cb) = self.on_confirm.take() {
            cb(window, cx);
        }
    }
    fn cancel(&mut self, window: &mut Window, cx: &mut App) {
        window.close_dialog(cx);
        if let Some(mut cb) = self.on_cancel.take() {
            cb(window, cx);
        }
    }
}

impl Render for MessageView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = tokens(cx).colors;
        let mut buttons = vec![dlg_btn(
            &pal,
            "msg-confirm",
            self.confirm_label,
            BtnKind::Primary,
            false,
            cx.listener(|this, _, window, cx| this.confirm(window, cx)),
        )];
        if !self.single {
            buttons.push(dlg_btn(
                &pal,
                "msg-cancel",
                self.cancel_label,
                BtnKind::Outline,
                false,
                cx.listener(|this, _, window, cx| this.cancel(window, cx)),
            ));
        }
        div()
            .id("message-view")
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap(px(SP_12))
            .w_full()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if is_enter(ev) {
                    this.confirm(window, cx);
                }
            }))
            .child(
                div()
                    .text_size(px(FS_13))
                    .text_color(pal.text)
                    .w_full()
                    .child(self.body.clone()),
            )
            .child(footer(&pal, buttons))
    }
}

impl Focusable for MessageView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AppRoot {
    fn open_message(
        &mut self,
        title: &'static str,
        message: impl Into<String>,
        single: bool,
        confirm_label: &'static str,
        cancel_label: &'static str,
        width: f32,
        window: &mut Window,
        cx: &mut App,
        on_confirm: Option<Callback>,
        on_cancel: Option<Callback>,
    ) {
        let view = cx.new(|cx| MessageView {
            body: message.into().into(),
            single,
            confirm_label,
            cancel_label,
            on_confirm,
            on_cancel,
            focus: cx.focus_handle(),
        });
        let v_builder = view.clone();
        let v_ok = view.clone();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let v_content = v_builder.clone();
            let v_enter = v_ok.clone();
            dialog
                .title(title)
                .w(px(width.clamp(DIALOG_W_SM, DIALOG_W_LG)))
                .p(px(DIALOG_PAD))
                .overlay_closable(false)
                .keyboard(true)
                .close_button(true)
                .content(move |body, _window, _cx| body.child(scroll_body("dialog-body-1", v_content.clone())))
                .on_ok(move |_, window, cx| {
                    v_enter.update(cx, |v, cx| v.confirm(window, cx));
                    false
                })
        });
    }

    pub fn message_dialog(
        &mut self,
        title: &'static str,
        message: impl Into<String>,
        single: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.open_message(
            title,
            message,
            single,
            "确认",
            "取消",
            DIALOG_W_MD,
            window,
            cx,
            None,
            None,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn message_two_dialog(
        &mut self,
        title: &'static str,
        message: impl Into<String>,
        confirm_label: &'static str,
        cancel_label: &'static str,
        window: &mut Window,
        cx: &mut App,
        on_confirm: impl FnOnce(&mut Window, &mut App) + 'static,
        on_cancel: impl FnOnce(&mut Window, &mut App) + 'static,
    ) {
        let mut oc = Some(on_confirm);
        let mut ocancel = Some(on_cancel);
        self.open_message(
            title,
            message,
            false,
            confirm_label,
            cancel_label,
            DIALOG_W_MD,
            window,
            cx,
            Some(Box::new(move |w, c| {
                if let Some(f) = oc.take() {
                    f(w, c);
                }
            })),
            Some(Box::new(move |w, c| {
                if let Some(f) = ocancel.take() {
                    f(w, c);
                }
            })),
        );
    }

    pub fn open_delete_task_confirm(&mut self, dic: &str, window: &mut Window, cx: &mut App) {
        let Some(task) = self.store.find(dic).cloned() else {
            return;
        };
        let root = self.self_weak.clone();
        let d = dic.to_string();
        self.message_two_dialog(
            "提示",
            format!("确定要删除任务[{}]吗？", task.file_name),
            "确认",
            "取消",
            window,
            cx,
            move |window, cx| {
                let d = d.clone();
                let _ = root.update(cx, |this, cx| {
                    this.remove_task_now(&d, window, cx);
                    cx.notify();
                });
            },
            |_, _| {},
        );
    }
}

impl AppRoot {
    /// 标题栏「软件声明」入口：旧版 ViewModel.ShowDeclare 的消息框形态（单按钮「确认」）。
    pub fn show_declaration_dialog(&mut self, window: &mut Window, cx: &mut App) {
        let mut text = String::new();
        for (i, p) in STATEMENT_PARAGRAPHS.iter().enumerate() {
            if i > 0 {
                text.push_str("\n\n");
            }
            text.push_str(p);
        }
        self.open_message(
            "软件声明",
            text,
            true,
            "确认",
            "取消",
            DIALOG_W_SM,
            window,
            cx,
            None,
            None,
        );
    }
}

// ═════════════════════════════ 2. 确认清除 ═════════════════════════════

struct ConfirmClearView {
    checked: bool,
    error: bool,
    on_confirm: Option<Callback>,
    focus: FocusHandle,
}

impl ConfirmClearView {
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.checked {
            self.error = true;
            cx.notify();
            return;
        }
        window.close_dialog(cx);
        if let Some(mut cb) = self.on_confirm.take() {
            cb(window, cx);
        }
    }
}

impl Focusable for ConfirmClearView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ConfirmClearView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = tokens(cx).colors;
        let mut col = div()
            .id("confirm-clear-view")
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap(px(SP_12))
            .w_full()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if is_enter(ev) {
                    this.confirm(window, cx);
                }
            }))
            .child(
                div()
                    .text_size(px(FS_13))
                    .text_color(pal.text)
                    .w_full()
                    .child("清除进度后不可恢复，请确认是否清除？如您确认，请勾选下方的确认框"),
            )
            .child(
                Checkbox::new("confirm-clear-check")
                    .checked(self.checked)
                    .label("确认清除")
                    .on_change(cx.listener(|this, checked: &bool, _window, cx| {
                        this.checked = *checked;
                        if this.checked {
                            this.error = false;
                        }
                        cx.notify();
                    })),
            );
        if self.error && !self.checked {
            col = col.child(
                div()
                    .text_size(px(FS_11))
                    .text_color(pal.danger)
                    .child("请勾选确认按钮"),
            );
        }
        col.child(footer(
            &pal,
            vec![
                dlg_btn(
                    &pal,
                    "cc-confirm",
                    "确认",
                    BtnKind::Primary,
                    false,
                    cx.listener(|this, _, window, cx| this.confirm(window, cx)),
                ),
                dlg_btn(
                    &pal,
                    "cc-cancel",
                    "取消",
                    BtnKind::Outline,
                    false,
                    cx.listener(|this, _, window, cx| {
                        window.close_dialog(cx);
                        let _ = this;
                    }),
                ),
            ],
        ))
    }
}

impl AppRoot {
    pub fn open_confirm_clear_completed(&mut self, window: &mut Window, cx: &mut App) {
        let root = self.self_weak.clone();
        let view = cx.new(|cx| ConfirmClearView {
            checked: false,
            error: false,
            on_confirm: Some(Box::new(move |window, cx| {
                let _ = root.update(cx, |this, cx| {
                    let items: Vec<String> = this
                        .store
                        .completed
                        .iter()
                        .map(|t| t.dic_name.clone())
                        .collect();
                    for dic in items {
                        this.remove_task_now(&dic, window, cx);
                    }
                    cx.notify();
                });
            })),
            focus: cx.focus_handle(),
        });
        let v_builder = view.clone();
        let v_ok = view.clone();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let v_content = v_builder.clone();
            let v_enter = v_ok.clone();
            dialog
                .title("确认清除")
                .w(px(DIALOG_W_SM))
                .p(px(DIALOG_PAD))
                .overlay_closable(false)
                .keyboard(true)
                .close_button(true)
                .content(move |body, _window, _cx| body.child(scroll_body("dialog-body-2", v_content.clone())))
                .on_ok(move |_, window, cx| {
                    v_enter.update(cx, |v, cx| v.confirm(window, cx));
                    false
                })
        });
    }
}

// ═════════════════════════════ 3. 软件声明 ═════════════════════════════

const STATEMENT_PARAGRAPHS: [&str; 5] = [
    "AITranslator皆仅供学习交流使用，开发者对使用本软件造成的问题不负任何责任。",
    "使用此软件翻译时，请遵守所使用模型或平台的相关规定",
    "所有使用本软件翻译的文件与其衍生成果均禁止任何形式的商用！",
    "所有使用本软件翻译的文件与其衍生成果均与软件制作者无关，请各位遵守法律，合法翻译。",
    "本软件为免费使用，如果您是付费购买的，请立刻举报您购买的平台",
];

struct StatementView {
    remaining: i32,
    on_agree: Option<Callback>,
    on_reject: Option<Callback>,
}

impl Render for StatementView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = tokens(cx).colors;
        let mut col = div().flex().flex_col().gap(px(SP_8)).w_full();
        for p in STATEMENT_PARAGRAPHS {
            col = col.child(
                div()
                    .text_size(px(FS_13))
                    .text_color(pal.text)
                    .w_full()
                    .child(p),
            );
        }
        let agree_label = if self.remaining > 0 {
            format!("同意 ({})", self.remaining)
        } else {
            "同意".to_string()
        };
        let agree_disabled = self.remaining > 0;
        div()
            .flex()
            .flex_col()
            .gap(px(SP_8))
            .w_full()
            .child(
                div()
                    .id("dialog-body-3")
                    .w_full()
                    .min_w(px(0.0))
                    .max_h(px(DIALOG_CONTENT_MAX_H))
                    .overflow_y_scroll()
                    .child(col),
            )
            .child(footer(
                &pal,
                vec![
                    dlg_btn(
                        &pal,
                        "stmt-agree",
                        agree_label,
                        BtnKind::Primary,
                        agree_disabled,
                        cx.listener(|this, _, window, cx| {
                            if this.remaining > 0 {
                                return;
                            }
                            window.close_dialog(cx);
                            if let Some(mut cb) = this.on_agree.take() {
                                cb(window, cx);
                            }
                        }),
                    ),
                    dlg_btn(
                        &pal,
                        "stmt-reject",
                        "拒绝",
                        BtnKind::Outline,
                        false,
                        cx.listener(|this, _, window, cx| {
                            window.close_dialog(cx);
                            if let Some(mut cb) = this.on_reject.take() {
                                cb(window, cx);
                            }
                        }),
                    ),
                ],
            ))
    }
}

impl AppRoot {
    pub fn open_statement_dialog(&mut self, window: &mut Window, cx: &mut App) {
        let root_agree = self.self_weak.clone();
        let view = cx.new(|_| StatementView {
            remaining: 5,
            on_agree: Some(Box::new(move |_window, cx| {
                let _ = root_agree.update(cx, |this, cx| {
                    this.config.agreed_statement = true;
                    match crate::engine::persist::json_save(&paths::config_path(), &this.config) {
                        Ok(()) => this.log("已同意软件声明"),
                        Err(e) => this.log(format!("保存声明状态失败：{}", e.message())),
                    }
                    cx.notify();
                });
            })),
            on_reject: Some(Box::new(|window, cx| {
                window.remove_window();
                cx.quit();
            })),
        });
        let v_builder = view.clone();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let v_content = v_builder.clone();
            dialog
                .title("软件声明")
                .w(px(DIALOG_W_SM))
                .p(px(DIALOG_PAD))
                .overlay_closable(false)
                .keyboard(true)
                .close_button(true)
                .content(move |body, _window, _cx| body.child(v_content.clone()))
        });
        // 倒计时 5 → 0
        let exec = cx.background_executor().clone();
        cx.spawn(async move |cx| {
            for _ in 0..5 {
                exec.timer(Duration::from_secs(1)).await;
                view.update(cx, |v, cx| {
                    v.remaining = (v.remaining - 1).max(0);
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

// ═════════════════════════════ 4. 检查更新 ═════════════════════════════

enum UpdateState {
    Checking,
    Failed,
    Done {
        need_update: bool,
        version: String,
        notes: String,
        url: String,
    },
}

struct CheckUpdateView {
    state: UpdateState,
}

impl Render for CheckUpdateView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = tokens(cx).colors;
        match &self.state {
            UpdateState::Checking => div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .py(px(SP_16))
                .text_size(px(FS_13))
                .text_color(pal.text_muted)
                .child("检查更新中…")
                .into_any_element(),
            UpdateState::Failed => div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .py(px(SP_16))
                .text_size(px(FS_13))
                .text_color(pal.text)
                .child("获取更新信息失败")
                .into_any_element(),
            UpdateState::Done {
                need_update,
                version,
                notes,
                url,
            } => {
                let mut col = div().flex().flex_col().gap(px(SP_8)).w_full();
                col = col.child(div().text_size(px(FS_11)).text_color(pal.text_muted).child(
                    if *need_update {
                        "有新的更新"
                    } else {
                        "当前已是最新版本"
                    },
                ));
                col = col.child(
                    div()
                        .text_size(px(FS_15))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(pal.text)
                        .child(version.clone()),
                );
                col = col.child(div().w_full().h(px(HAIRLINE)).bg(pal.border));
                col = col.child(
                    div()
                        .id("update-notes")
                        .max_h(px(DIALOG_NOTES_MAX_H))
                        .overflow_y_scroll()
                        .w_full()
                        .text_size(px(FS_13))
                        .text_color(pal.text)
                        .child(if notes.is_empty() {
                            "暂无更新日志".to_string()
                        } else {
                            notes.clone()
                        }),
                );
                if *need_update {
                    let url_c = url.clone();
                    col = col.child(footer(
                        &pal,
                        vec![text_btn(
                            &pal,
                            "update-download",
                            "去下载",
                            None,
                            TEXT_BTN_WIDE,
                            BUTTON_H,
                            BtnKind::Outline,
                            false,
                            false,
                            None,
                            move |_, _window, _cx| {
                                let _ = crate::engine::fs_util::open_url(&url_c);
                            },
                        )],
                    ));
                }
                col.into_any_element()
            }
        }
    }
}

fn parse_version(s: &str) -> Option<(i64, i64, i64)> {
    let s = s.trim().trim_start_matches(|c: char| !c.is_ascii_digit());
    let mut it = s.split(|c: char| !c.is_ascii_digit());
    let a = it.next()?.parse().ok()?;
    let b = it.next()?.parse().ok()?;
    let c = it.next()?.parse().ok()?;
    Some((a, b, c))
}

fn is_need_upgrade(local: (i64, i64, i64), remote: (i64, i64, i64), is_beta: bool) -> bool {
    if remote.0 != local.0 {
        return remote.0 > local.0;
    }
    if remote.1 != local.1 {
        return remote.1 > local.1;
    }
    if remote.2 != local.2 {
        return remote.2 > local.2;
    }
    is_beta
}

fn fetch_latest_release() -> Result<(String, String, String), String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Tauri-fetch")
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get("https://api.github.com/repos/Kun-ov0/AITranslator_Rust/releases/latest")
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let json: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
    let name = json
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if name.is_empty() {
        return Err("缺少版本号".into());
    }
    let body = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/Kun-ov0/AITranslator_Rust")
        .to_string();
    Ok((name, body, url))
}

impl AppRoot {
    pub fn open_check_update_dialog(&mut self, window: &mut Window, cx: &mut App) {
        let view = cx.new(|_| CheckUpdateView {
            state: UpdateState::Checking,
        });
        let v_builder = view.clone();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let v_content = v_builder.clone();
            dialog
                .title("检查更新")
                .w(px(DIALOG_W_MD))
                .p(px(DIALOG_PAD))
                .overlay_closable(false)
                .keyboard(true)
                .close_button(true)
                .content(move |body, _window, _cx| body.child(scroll_body("dialog-body-4", v_content.clone())))
        });
        let task = cx.background_spawn(async move { fetch_latest_release() });
        cx.spawn(async move |cx| {
            let res = task.await;
            view.update(cx, |v, cx| {
                v.state = match res {
                    Ok((name, notes, url)) => {
                        let remote = parse_version(&name).unwrap_or((i64::MAX, 0, 0));
                        let local = parse_version(env!("CARGO_PKG_VERSION")).unwrap_or((0, 0, 0));
                        let is_beta = env!("CARGO_PKG_VERSION").contains("beta");
                        UpdateState::Done {
                            need_update: is_need_upgrade(local, remote, is_beta),
                            version: name,
                            notes,
                            url,
                        }
                    }
                    Err(_) => UpdateState::Failed,
                };
                cx.notify();
            });
        })
        .detach();
    }
}

// ═════════════════════════════ 8. 设置名称 ═════════════════════════════

#[derive(Clone, Debug)]
pub enum CommNameMode {
    Create,
    Rename(String),
}

struct SetCommNameView {
    input: Entity<InputState>,
    existing: Vec<String>,
    original: Option<String>,
    error: Option<String>,
    on_ok: Option<Box<dyn FnMut(String, &mut Window, &mut App)>>,
    focus: FocusHandle,
}

impl SetCommNameView {
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.error = Some("名称不能为空".into());
            cx.notify();
            return;
        }
        let dup = self
            .existing
            .iter()
            .any(|n| n == &name && self.original.as_deref() != Some(n.as_str()));
        if dup {
            self.error = Some("已存在同名的加载器配置".into());
            cx.notify();
            return;
        }
        window.close_dialog(cx);
        if let Some(mut cb) = self.on_ok.take() {
            cb(name, window, cx);
        }
    }
}

impl Focusable for SetCommNameView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SetCommNameView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = tokens(cx).colors;
        let mut col = div()
            .id("set-comm-name-view")
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap(px(SP_8))
            .w_full()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if is_enter(ev) {
                    this.submit(window, cx);
                }
            }))
            .child(
                div()
                    .text_size(px(FS_13))
                    .text_color(pal.text)
                    .child("请输入加载器配置的名称"),
            )
            .child(Input::new(&self.input).w_full().h(px(CONTROL_H)));
        if let Some(err) = &self.error {
            col = col.child(
                div()
                    .text_size(px(FS_11))
                    .text_color(pal.danger)
                    .child(err.clone()),
            );
        }
        col.child(footer(
            &pal,
            vec![dlg_btn(
                &pal,
                "cn-confirm",
                "确认",
                BtnKind::Primary,
                false,
                cx.listener(|this, _, window, cx| this.submit(window, cx)),
            )],
        ))
    }
}

impl AppRoot {
    pub fn open_set_comm_name_dialog(
        &mut self,
        mode: CommNameMode,
        window: &mut Window,
        cx: &mut App,
    ) {
        let existing: Vec<String> = self
            .templates
            .communicators
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let (default_value, original) = match &mode {
            CommNameMode::Create => (String::new(), None),
            CommNameMode::Rename(from) => (from.clone(), Some(from.clone())),
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(default_value));
        input.update(cx, |s, cx| s.focus(window, cx));

        let root = self.self_weak.clone();
        let mode_c = mode.clone();
        let on_ok: Box<dyn FnMut(String, &mut Window, &mut App)> =
            Box::new(move |name, window, cx| {
                let mode = mode_c.clone();
                let _ = root.update(cx, |this, cx| {
                    match mode {
                        CommNameMode::Create => this.create_comm_preset(&name, window, cx),
                        CommNameMode::Rename(from) => {
                            this.rename_comm_preset(&from, &name, window, cx)
                        }
                    }
                    cx.notify();
                });
            });
        let view = cx.new(|cx| SetCommNameView {
            input,
            existing,
            original,
            error: None,
            on_ok: Some(on_ok),
            focus: cx.focus_handle(),
        });
        let v_builder = view.clone();
        let v_ok = view.clone();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let v_content = v_builder.clone();
            let v_enter = v_ok.clone();
            dialog
                .title("设置名称")
                .w(px(DIALOG_W_MD))
                .p(px(DIALOG_PAD))
                .overlay_closable(false)
                .keyboard(true)
                .close_button(true)
                .content(move |body, _window, _cx| body.child(scroll_body("dialog-body-5", v_content.clone())))
                .on_ok(move |_, window, cx| {
                    v_enter.update(cx, |v, cx| v.submit(window, cx));
                    false
                })
        });
    }

    pub fn open_delete_comm_confirm(&mut self, window: &mut Window, cx: &mut App) {
        let Some(name) = self.comm_preset.clone() else {
            return;
        };
        let root = self.self_weak.clone();
        self.message_two_dialog(
            "提示",
            "配置删除后不可恢复，请确认是否要删除",
            "确认",
            "取消",
            window,
            cx,
            move |window, cx| {
                let name = name.clone();
                let _ = root.update(cx, |this, cx| {
                    this.delete_comm_preset_now(&name, window, cx);
                    cx.notify();
                });
            },
            |_, _| {},
        );
    }
}

// ═════════════════════════════ 5. 任务设置（SetTrans） ═════════════════════════════

struct ReplaceRow {
    from: Entity<InputState>,
    to: Entity<InputState>,
}

type SaveTransCb = Box<dyn FnMut(String, Vec<(String, String)>, &mut Window, &mut App)>;

struct SetTransView {
    sel: Entity<SelectState<SearchableVec<String>>>,
    rows: Vec<ReplaceRow>,
    error: Option<&'static str>,
    on_save: Option<SaveTransCb>,
    focus: FocusHandle,
}

impl SetTransView {
    fn row_values(&self, cx: &App) -> Vec<(String, String)> {
        self.rows
            .iter()
            .map(|r| {
                (
                    r.from.read(cx).value().to_string(),
                    r.to.read(cx).value().to_string(),
                )
            })
            .collect()
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pairs = self.row_values(cx);
        if pairs.iter().any(|(from, _)| from.trim().is_empty()) {
            self.error = Some("存在空被替换字");
            cx.notify();
            return;
        }
        let mut seen = std::collections::HashSet::new();
        if pairs.iter().any(|(from, _)| !seen.insert(from.clone())) {
            self.error = Some("存在重复的被替换字");
            cx.notify();
            return;
        }
        let tpl = self
            .sel
            .read(cx)
            .selected_value()
            .map(|s| s.to_string())
            .unwrap_or_default();
        window.close_dialog(cx);
        if let Some(mut cb) = self.on_save.take() {
            cb(tpl, pairs, window, cx);
        }
    }

    fn move_row(&mut self, ix: usize, up: bool) {
        if up && ix > 0 {
            self.rows.swap(ix, ix - 1);
        } else if !up && ix + 1 < self.rows.len() {
            self.rows.swap(ix, ix + 1);
        }
    }
}

impl Focusable for SetTransView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SetTransView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = tokens(cx).colors;
        let mut col = div()
            .id("set-trans-view")
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap(px(SP_8))
            .w_full()
            .child(field_stack(
                &pal,
                "翻译模板",
                Some("选择该任务使用的翻译模板；模板外的替换词可在下方继续添加。"),
                Select::new(&self.sel)
                    .w_full()
                    .h(px(CONTROL_H))
                    .placeholder("请选择翻译模板"),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SP_4))
                    .mt(px(SP_4))
                    .child(
                        div()
                            .text_size(px(FS_12))
                            .text_color(pal.text)
                            .child("请添加你额外要替换的名词:"),
                    )
                    .child(help_tip(&pal, "st-help", "在这里添加模板外额外要替换的词")),
            );

        let n = self.rows.len();
        let list_h = if n == 0 {
            0.0
        } else {
            ((n as f32) * NUM_INPUT_H - SP_4).min(DIALOG_LIST_MAX_H)
        };
        let mut list = div()
            .id("set-trans-list")
            .flex()
            .flex_col()
            .gap(px(SP_4))
            .w_full()
            .h(px(list_h))
            .overflow_y_scroll();
        for (ix, row) in self.rows.iter().enumerate() {
            let up = icon_btn(
                &pal,
                "st-up",
                IconName::ChevronUp,
                20.0,
                12.0,
                Some("上移"),
                ix == 0,
                false,
                cx.listener(move |this, _, _window, cx| {
                    this.move_row(ix, true);
                    cx.notify();
                }),
            );
            let down = icon_btn(
                &pal,
                "st-down",
                IconName::ChevronDown,
                20.0,
                12.0,
                Some("下移"),
                ix + 1 == n,
                false,
                cx.listener(move |this, _, _window, cx| {
                    this.move_row(ix, false);
                    cx.notify();
                }),
            );
            let rm = icon_btn(
                &pal,
                "st-rm",
                IconName::Minus,
                20.0,
                12.0,
                None,
                false,
                false,
                cx.listener(move |this, _, _window, cx| {
                    if ix < this.rows.len() {
                        this.rows.remove(ix);
                    }
                    cx.notify();
                }),
            );
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SP_4))
                    .h(px(NUM_INPUT_H))
                    .w_full()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(Input::new(&row.from).w_full().h(px(NUM_INPUT_H))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(FS_12))
                            .text_color(pal.text_muted)
                            .child("→"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .child(Input::new(&row.to).w_full().h(px(NUM_INPUT_H))),
                    )
                    .child(up)
                    .child(down)
                    .child(rm),
            );
        }
        col = col.child(list);

        let add = icon_btn(
            &pal,
            "st-add",
            IconName::Plus,
            20.0,
            12.0,
            None,
            false,
            false,
            cx.listener(|this, _, window, cx| {
                let from = cx.new(|cx| InputState::new(window, cx));
                let to = cx.new(|cx| InputState::new(window, cx));
                this.rows.push(ReplaceRow { from, to });
                cx.notify();
            }),
        );
        col = col.child(div().flex().justify_end().w_full().child(add));

        if let Some(err) = self.error {
            col = col.child(div().text_size(px(FS_11)).text_color(pal.danger).child(err));
        }
        col.child(footer(
            &pal,
            vec![
                dlg_btn(
                    &pal,
                    "st-confirm",
                    "确认",
                    BtnKind::Primary,
                    false,
                    cx.listener(|this, _, window, cx| this.confirm(window, cx)),
                ),
                dlg_btn(
                    &pal,
                    "st-cancel",
                    "取消",
                    BtnKind::Outline,
                    false,
                    cx.listener(|this, _, window, cx| {
                        window.close_dialog(cx);
                        let _ = this;
                    }),
                ),
            ],
        ))
    }
}

impl AppRoot {
    pub fn open_task_settings_dialog(&mut self, dic: &str, window: &mut Window, cx: &mut App) {
        let Some(task) = self.store.find(dic).cloned() else {
            return;
        };
        let names: Vec<String> = self
            .templates
            .template_configs
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let sel_name = task
            .template_config
            .clone()
            .filter(|n| names.iter().any(|x| x == n))
            .or_else(|| names.first().cloned());
        let names_c = names.clone();
        let sel_name_c = sel_name.clone();
        let sel = {
            let w = &mut *window;
            cx.new(move |cx| {
                let ix = sel_name_c
                    .as_ref()
                    .and_then(|n| names_c.iter().position(|x| x == n))
                    .map(gpui_kit::component::IndexPath::new);
                SelectState::new(SearchableVec::new(names_c.clone()), ix, w, cx)
            })
        };
        let mut rows = Vec::new();
        for (from, to) in &task.replaces {
            let f = from.clone();
            let t = to.clone();
            let from_input = cx.new(|cx| InputState::new(window, cx).default_value(f));
            let to_input = cx.new(|cx| InputState::new(window, cx).default_value(t));
            rows.push(ReplaceRow {
                from: from_input,
                to: to_input,
            });
        }
        let root = self.self_weak.clone();
        let dic_c = dic.to_string();
        let view = cx.new(|cx| SetTransView {
            sel,
            rows,
            error: None,
            on_save: Some(Box::new(move |tpl, pairs, _window, cx| {
                let dic = dic_c.clone();
                let _ = root.update(cx, |this, cx| {
                    let mut msg = String::new();
                    if let Some(t) = this.store.find_mut(&dic) {
                        if !tpl.is_empty() {
                            t.template_config = Some(tpl);
                        }
                        t.replaces = pairs;
                        msg = match t.save_config() {
                            Err(e) => format!("保存任务配置失败：{}", e.message()),
                            Ok(()) => format!("已更新任务[{}]的翻译参数", t.file_name),
                        };
                    }
                    if !msg.is_empty() {
                        this.log(msg);
                    }
                    cx.notify();
                });
            })),
            focus: cx.focus_handle(),
        });
        let v_builder = view.clone();
        let v_ok = view.clone();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let v_content = v_builder.clone();
            let v_enter = v_ok.clone();
            dialog
                .title("任务设置")
                .w(px(DIALOG_W_LG))
                .p(px(DIALOG_PAD))
                .overlay_closable(false)
                .keyboard(true)
                .close_button(true)
                .content(move |body, _window, _cx| body.child(scroll_body("dialog-body-6", v_content.clone())))
                .on_ok(move |_, window, cx| {
                    v_enter.update(cx, |v, cx| v.confirm(window, cx));
                    false
                })
        });
    }
}

// ═════════════════════════════ 6. 手动翻译设置 ═════════════════════════════

struct ManualSettingsView {
    root: Entity<AppRoot>,
    focus: FocusHandle,
}

impl Focusable for ManualSettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ManualSettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let pal = tk.colors;
        let root = self.root.read(cx);
        let manual = &root.manual;
        let body = div()
            .flex()
            .flex_col()
            .gap(px(SP_12))
            .w_full()
            .child(field_stack(
                &pal,
                "人设",
                Some("手动翻译时模型扮演的角色设定，留空则只发送下方提示词。"),
                Textarea::new(&manual.system_prompt)
                    .w_full()
                    .h(px(PROMPT_AREA_H))
                    .p(px(SP_6))
                    .text_size(px(FS_12)),
            ))
            .child(field_stack(
                &pal,
                "提示词",
                Some("附加在原文前的翻译指令，用于控制输出格式与语气。"),
                Input::new(&manual.prompt).w_full().h(px(CONTROL_H)),
            ))
            .child(
                div()
                    .text_size(px(FS_12))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(pal.text)
                    .child("生成参数"),
            )
            .child(crate::ui::views::template::param_group(
                &pal,
                &manual.params,
            ));
        div()
            .id("manual-settings-view")
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap(px(SP_8))
            .w_full()
            .child(
                div()
                    .id("dialog-body-7")
                    .w_full()
                    .min_w(px(0.0))
                    .max_h(px(DIALOG_CONTENT_MAX_H))
                    .overflow_y_scroll()
                    .child(body),
            )
            .child(footer(
                &pal,
                vec![dlg_btn(
                    &pal,
                    "ms-done",
                    "完成",
                    BtnKind::Primary,
                    false,
                    cx.listener(|_this, _, window, cx| {
                        window.close_dialog(cx);
                    }),
                )],
            ))
    }
}

impl AppRoot {
    pub fn open_manual_settings_dialog(&mut self, window: &mut Window, cx: &mut App) {
        let Some(root) = self.self_weak.upgrade() else {
            return;
        };
        let view = cx.new(|cx| ManualSettingsView {
            root,
            focus: cx.focus_handle(),
        });
        let v_builder = view.clone();
        let v_ok = view.clone();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let v_content = v_builder.clone();
            let v_done = v_ok.clone();
            dialog
                .title("手动翻译设置")
                .w(px(DIALOG_W_MD))
                .p(px(DIALOG_PAD))
                .overlay_closable(false)
                .keyboard(true)
                .close_button(true)
                .content(move |body, _window, _cx| body.child(v_content.clone()))
                .on_ok(move |_, window, cx| {
                    window.close_dialog(cx);
                    let _ = &v_done;
                    false
                })
        });
    }
}

// ═════════════════════════════ 7. 更多配置 ═════════════════════════════

struct MoreLlamaView {
    root: Entity<AppRoot>,
}

impl Render for MoreLlamaView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = tokens(cx).colors;
        let checked = self.root.read(cx).comm.flash_attention;
        div()
            .flex()
            .flex_col()
            .gap(px(SP_8))
            .w_full()
            .child(
                div()
                    .text_size(px(FS_12))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(pal.text)
                    .child("Flash attention"),
            )
            .child(
                div()
                    .text_size(px(FS_11))
                    .text_color(pal.text_muted)
                    .whitespace_normal()
                    .child("开启后可降低显存占用并提升推理速度，部分模型或显卡可能不兼容。"),
            )
            .child(
                Checkbox::new("more-flash-attn")
                    .checked(checked)
                    .label("启用 Flash attention")
                    .on_change(cx.listener(|this, checked: &bool, _window, cx| {
                        let v = *checked;
                        this.root.update(cx, |root, cx| {
                            root.comm.flash_attention = v;
                            root.refresh_comm_current(cx);
                        });
                        cx.notify();
                    })),
            )
            .child(footer(
                &pal,
                vec![dlg_btn(
                    &pal,
                    "more-done",
                    "完成",
                    BtnKind::Primary,
                    false,
                    cx.listener(|_this, _, window, cx| {
                        window.close_dialog(cx);
                    }),
                )],
            ))
    }
}

impl AppRoot {
    pub fn open_more_llama_dialog(&mut self, window: &mut Window, cx: &mut App) {
        let Some(root) = self.self_weak.upgrade() else {
            return;
        };
        let view = cx.new(|_| MoreLlamaView { root });
        let v_builder = view.clone();
        let v_ok = view.clone();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let v_content = v_builder.clone();
            let v_done = v_ok.clone();
            dialog
                .title("更多配置")
                .w(px(DIALOG_W_SM))
                .p(px(DIALOG_PAD))
                .overlay_closable(false)
                .keyboard(true)
                .close_button(true)
                .content(move |body, _window, _cx| body.child(scroll_body("dialog-body-8", v_content.clone())))
                .on_ok(move |_, window, cx| {
                    window.close_dialog(cx);
                    let _ = &v_done;
                    false
                })
        });
    }
}

// ═════════════════════════════ 9/10. 规则测试 ═════════════════════════════

#[derive(Clone)]
enum TestResult {
    NeedClean,
    NoNeedClean,
    VerifyPass,
    VerifyFail(String),
    RuleError(String),
}

struct TestCleanView {
    input: Entity<InputState>,
    rule: Result<CleanRule, String>,
    testing: bool,
    result: Option<TestResult>,
    focus: FocusHandle,
}

impl TestCleanView {
    fn run(&mut self, cx: &App) {
        self.testing = false;
        let text = self.input.read(cx).value().to_string();
        self.result = Some(match &self.rule {
            Ok(rule) => {
                if rule.keep(&text) {
                    TestResult::NoNeedClean
                } else {
                    TestResult::NeedClean
                }
            }
            Err(e) => TestResult::RuleError(e.clone()),
        });
    }
}

impl Focusable for TestCleanView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TestCleanView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = tokens(cx).colors;
        let testing = self.testing;
        let result = self.result.clone();
        let mut inner = div()
            .id("test-clean-view")
            .track_focus(&self.focus)
            .relative()
            .flex()
            .flex_col()
            .gap(px(SP_8))
            .w_full()
            .child(
                div()
                    .text_size(px(FS_13))
                    .text_color(pal.text)
                    .child("请在下方输入您要测试的文本并点击[测试]按钮"),
            )
            .child(Input::new(&self.input).w_full().h(px(CONTROL_H)));
        if let Some(r) = &result {
            let (bg, fg, label): (gpui_kit::Hsla, gpui_kit::Hsla, String) = match r {
                TestResult::NeedClean => (pal.danger, pal.on_accent, "需要清理".into()),
                TestResult::NoNeedClean => (pal.success, pal.on_accent, "无需清理".into()),
                TestResult::RuleError(msg) => (pal.track, pal.danger, msg.clone()),
                TestResult::VerifyPass => (pal.success, pal.on_accent, "校验通过".into()),
                TestResult::VerifyFail(msg) => (pal.danger, pal.on_accent, msg.clone()),
            };
            inner = inner.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .h(px(RESULT_BANNER_H))
                    .rounded(px(R_4))
                    .bg(bg)
                    .text_color(fg)
                    .text_size(px(FS_12))
                    .child(label),
            );
        }
        inner = inner.child(div().flex().justify_end().w_full().child(text_btn(
            &pal,
            "tc-test",
            "测试",
            None,
            DLG_BTN_W,
            DLG_BTN_H,
            BtnKind::Primary,
            testing,
            false,
            None,
            cx.listener(|this, _, _window, cx| {
                if this.testing {
                    return;
                }
                this.testing = true;
                cx.notify();
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    let _ = this.update(cx, |v, cx| {
                        v.run(cx);
                        cx.notify();
                    });
                })
                .detach();
            }),
        )));
        if testing {
            inner = inner.child(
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
                            .text_size(px(FS_13))
                            .text_color(pal.text)
                            .child("识别中…"),
                    ),
            );
        }
        inner
    }
}

impl AppRoot {
    pub fn open_test_clean_dialog(&mut self, window: &mut Window, cx: &mut App) {
        let rule = self.selected_clean_rule(cx);
        let input = cx.new(|cx| InputState::new(window, cx));
        input.update(cx, |s, cx| s.focus(window, cx));
        let view = cx.new(|cx| TestCleanView {
            input,
            rule,
            testing: false,
            result: None,
            focus: cx.focus_handle(),
        });
        let v_builder = view.clone();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let v_content = v_builder.clone();
            dialog
                .title("测试")
                .w(px(DIALOG_W_MD))
                .p(px(DIALOG_PAD))
                .overlay_closable(false)
                .keyboard(true)
                .close_button(true)
                .content(move |body, _window, _cx| body.child(scroll_body("dialog-body-9", v_content.clone())))
        });
    }
}

struct TestVerifyView {
    before: Entity<InputState>,
    after: Entity<InputState>,
    rule: Result<VerifyRule, String>,
    result: Option<TestResult>,
    focus: FocusHandle,
}

impl TestVerifyView {
    fn run(&mut self, cx: &App) {
        let before = self.before.read(cx).value().to_string();
        let after = self.after.read(cx).value().to_string();
        self.result = Some(match &self.rule {
            Ok(rule) => match rule.verify(&before, &after) {
                Ok(()) => TestResult::VerifyPass,
                Err(msg) => TestResult::VerifyFail(msg),
            },
            Err(e) => TestResult::RuleError(e.clone()),
        });
    }
}

impl Focusable for TestVerifyView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TestVerifyView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = tokens(cx).colors;
        let result = self.result.clone();
        let mut col = div()
            .id("test-verify-view")
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap(px(SP_8))
            .w_full()
            .child(
                div()
                    .text_size(px(FS_13))
                    .text_color(pal.text)
                    .child("请在下方输入您要测试的文本并点击[测试]按钮"),
            )
            .child(field_stack(
                &pal,
                "翻译前文本",
                None,
                Input::new(&self.before).w_full().h(px(CONTROL_H)),
            ))
            .child(field_stack(
                &pal,
                "翻译后文本",
                None,
                Input::new(&self.after).w_full().h(px(CONTROL_H)),
            ));
        if let Some(r) = &result {
            let (bg, fg, label): (gpui_kit::Hsla, gpui_kit::Hsla, String) = match r {
                TestResult::VerifyPass => (pal.success, pal.on_accent, "校验通过".into()),
                TestResult::VerifyFail(msg) => (pal.danger, pal.on_accent, msg.clone()),
                TestResult::RuleError(msg) => (pal.track, pal.danger, msg.clone()),
                _ => (pal.success, pal.on_accent, String::new()),
            };
            col = col.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .min_h(px(RESULT_BANNER_H))
                    .rounded(px(R_4))
                    .bg(bg)
                    .text_color(fg)
                    .text_size(px(FS_12))
                    .whitespace_normal()
                    .child(label),
            );
        }
        col.child(div().flex().justify_end().w_full().child(text_btn(
            &pal,
            "tv-test",
            "测试",
            None,
            DLG_BTN_W,
            DLG_BTN_H,
            BtnKind::Primary,
            false,
            false,
            None,
            cx.listener(|this, _, _window, cx| {
                this.run(cx);
                cx.notify();
            }),
        )))
    }
}

impl AppRoot {
    pub fn open_test_verify_dialog(&mut self, window: &mut Window, cx: &mut App) {
        let rule = self.selected_verify_rule(cx);
        let before = cx.new(|cx| InputState::new(window, cx));
        let after = cx.new(|cx| InputState::new(window, cx));
        before.update(cx, |s, cx| s.focus(window, cx));
        let view = cx.new(|cx| TestVerifyView {
            before,
            after,
            rule,
            result: None,
            focus: cx.focus_handle(),
        });
        let v_builder = view.clone();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            let v_content = v_builder.clone();
            dialog
                .title("测试")
                .w(px(DIALOG_W_MD))
                .p(px(DIALOG_PAD))
                .overlay_closable(false)
                .keyboard(true)
                .close_button(true)
                .content(move |body, _window, _cx| body.child(scroll_body("dialog-body-10", v_content.clone())))
        });
    }
}

