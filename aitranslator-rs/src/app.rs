//! 应用状态与命令：任务、配置、模板、通讯器、手动翻译、日志与后台事件泵。

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyWindowHandle, App, ClipboardItem, Context, Entity, FocusHandle, Focusable, IntoElement,
    Render, ScrollHandle, Window,
};

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::select::{SearchableVec, SelectEvent, SelectState};
use gpui_kit::component::slider::{SliderEvent, SliderState};

use crate::core::config::{
    CommunicatorConfig, CommunicatorType, ConfigSaveBase, ConfigSaveSet, ExampleDialogue,
    TaskState, TemplateConfigData, TemplateKind, TranslateParams,
};
use crate::core::paths::{self, GenFile};
use crate::core::store::TaskStore;
use crate::core::task::Task;
use crate::core::templates::{self, TemplateItem, TemplateStore};
use crate::engine::communicator::build_communicator;
use crate::engine::fs_util;
use crate::engine::runner::{self, CancelFlag, EngineEvent, Outcome, RunConfig};
use crate::engine::translate_data::AnyData;
use crate::state::*;

// ───────────────────────────── 基础枚举 ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveView {
    Translating,
    Completed,
    Manual,
    Settings,
    Templates,
    Logs,
}

impl ActiveView {
    pub const ALL: [ActiveView; 6] = [
        ActiveView::Translating,
        ActiveView::Completed,
        ActiveView::Manual,
        ActiveView::Settings,
        ActiveView::Templates,
        ActiveView::Logs,
    ];

    pub fn title(self) -> &'static str {
        match self {
            ActiveView::Translating => "未完成",
            ActiveView::Completed => "已完成",
            ActiveView::Manual => "手动翻译",
            ActiveView::Settings => "设置",
            ActiveView::Templates => "模板",
            ActiveView::Logs => "日志",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldId {
    SetRetryText,
    SetRetrySlider,
    SetConcurrencyText,
    SetConcurrencySlider,
    TplHistoryText,
    TplHistorySlider,
    TplParamText(usize, ParamKey),
    TplParamSlider(usize, ParamKey),
    TplStops(usize),
    CommGpuText,
    CommGpuSlider,
    CommCtxText,
    CommCtxSlider,
    ManualParamText(ParamKey),
    ManualParamSlider(ParamKey),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelId {
    SettingsMtool,
    SettingsTpp,
    SettingsSrt,
    SettingsTxt,
    TplConfig,
    TplDic,
    TplPrompt,
    TplReplace,
    TplClean,
    TplVerify,
    CommMode,
    CommInstruct,
    CommPreset,
}

pub enum BgMsg {
    Engine { dic: String, ev: EngineEvent },
    Manual(Result<(String, f64), String>),
}

pub struct ActiveJob {
    pub dic: String,
    pub cancel: CancelFlag,
}

pub struct LogLine {
    pub stamp: String,
    pub msg: String,
}

/// 把全部日志拼成纯文本（每行 `[时间]内容`），供「复制全部」写入剪贴板。
pub fn logs_to_text(logs: &VecDeque<LogLine>) -> String {
    let mut out = String::new();
    for (i, line) in logs.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push('[');
        out.push_str(&line.stamp);
        out.push(']');
        out.push_str(&line.msg);
    }
    out
}

// ───────────────────────────── AppRoot ─────────────────────────────

pub struct AppRoot {
    pub self_weak: gpui_kit::WeakEntity<AppRoot>,
    pub active: ActiveView,
    pub focus: FocusHandle,
    pub window_handle: AnyWindowHandle,

    pub store: TaskStore,
    pub config: ConfigSaveBase,
    pub templates: TemplateStore,
    pub logs: VecDeque<LogLine>,
    pub log_scroll: ScrollHandle,
    pub list_scroll: ScrollHandle,
    pub done_scroll: ScrollHandle,
    pub model_scroll: ScrollHandle,
    pub log_follow: bool,
    pub logs_copied: bool,
    pub logs_copy_seq: u32,
    pub drag_hover: bool,
    pub dark_theme: bool,

    tx: Arc<Mutex<Sender<BgMsg>>>,
    rx: Receiver<BgMsg>,
    pub active_job: Option<ActiveJob>,
    pending_remove: Option<String>,

    pub show_new_menu: bool,
    pub show_model_panel: bool,
    pub tray: Option<crate::platform::Tray>,
    pending_statement: bool,

    pub comm: CommunicatorConfig,
    pub comm_preset: Option<String>,
    pub comm_loaded: bool,
    pub comm_loading: bool,
    pub comm_progress: f32,
    pub comm_overlay: Option<String>,
    pub comm_vm: CommVm,
    pub comm_current: CommunicatorConfig,

    pub manual: ManualVm,
    pub settings_vm: SettingsVm,
    pub settings_draft: Option<ConfigSaveSet>,
    pub template_vm: TemplateVm,
    pub template_draft: Option<TemplateConfigData>,
    pub template_saved: Option<TemplateConfigData>,
    pub template_current: Option<String>,

    last_template_scan: Instant,
    last_template_snapshot: Vec<String>,
    subs: Vec<gpui_kit::Subscription>,
}

impl AppRoot {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let window_handle = window.window_handle();

        // 基础目录：确保数据目录存在。
        let root = paths::root();
        let _ = std::fs::create_dir_all(root.join(paths::TRANSLATED_DIR));
        let _ = std::fs::create_dir_all(root.join(paths::TEMPLATES_DIR));
        let _ = std::fs::create_dir_all(root.join(paths::COMMUNICATOR_DIR));
        let _ = std::fs::create_dir_all(paths::instruct_root());

        let mut config: ConfigSaveBase = if paths::config_path().is_file() {
            crate::engine::persist::json_load(&paths::config_path()).unwrap_or_default()
        } else {
            ConfigSaveBase::default()
        };
        if config.set.translate_failed_times == 0 {
            config.set.translate_failed_times = 3;
        }
        if !paths::config_path().is_file() {
            let _ = crate::engine::persist::json_save(&paths::config_path(), &config);
        }

        let templates = TemplateStore::scan();
        let store = TaskStore::load();

        // 当前通讯器：优先默认预设，其次第一项，否则兜底默认值。
        let preset_names: Vec<String> = templates
            .communicators
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let preset = config
            .default_communicator
            .clone()
            .filter(|n| preset_names.iter().any(|p| p == n))
            .or_else(|| preset_names.first().cloned());
        let comm =
            load_comm_config(&templates, preset.as_deref()).unwrap_or_else(|| CommunicatorConfig {
                server_url: "http://127.0.0.1:5000/v1".into(),
                ..Default::default()
            });
        let instruct_names: Vec<String> =
            templates.instructs.iter().map(|t| t.name.clone()).collect();
        let comm_vm = CommVm::new(
            window,
            cx,
            &comm,
            &instruct_names,
            &preset_names,
            preset.as_deref(),
        );
        let comm_current = comm.clone();

        let config_names: Vec<String> = templates
            .template_configs
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let manual = ManualVm::new(window, cx);
        let settings_vm = SettingsVm::new(window, cx, &config.set, &config_names);
        let template_vm = TemplateVm::new(
            window,
            cx,
            &config_names,
            config_names.first().map(|s| s.as_str()),
        );

        let pending_statement = !config.agreed_statement;
        let (tx, rx) = channel();
        let self_weak = cx.entity().downgrade();
        let mut app = Self {
            self_weak,
            active: ActiveView::Translating,
            focus: cx.focus_handle(),
            window_handle,
            store,
            config,
            templates,
            logs: VecDeque::new(),
            log_scroll: ScrollHandle::new(),
            list_scroll: ScrollHandle::new(),
            done_scroll: ScrollHandle::new(),
            model_scroll: ScrollHandle::new(),
            log_follow: true,
            logs_copied: false,
            logs_copy_seq: 0,
            drag_hover: false,
            dark_theme: crate::theme::is_dark(cx),
            tx: Arc::new(Mutex::new(tx)),
            rx,
            active_job: None,
            pending_remove: None,
            show_new_menu: false,
            show_model_panel: false,
            tray: crate::platform::init_tray(),
            pending_statement,
            comm_loaded: false,
            comm_loading: false,
            comm_progress: 0.0,
            comm_overlay: None,
            comm_vm,
            comm_current,
            comm,
            comm_preset: preset.clone(),
            manual,
            settings_vm,
            settings_draft: None,
            template_vm,
            template_draft: None,
            template_saved: None,
            template_current: None,
            last_template_scan: Instant::now(),
            last_template_snapshot: Vec::new(),
            subs: Vec::new(),
        };
        app.last_template_snapshot = app.template_vm_snapshot();
        app.load_initial_template(window, cx);
        app.wire(window, cx);
        app.log("程序启动");
        app
    }

    // ───────────────────────────── 订阅与泵 ─────────────────────────────

    fn wire(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wh = self.window_handle;

        // 输入框
        let inputs: Vec<(Entity<InputState>, FieldId)> = vec![
            (self.settings_vm.retry.input.clone(), FieldId::SetRetryText),
            (
                self.template_vm.history.input.clone(),
                FieldId::TplHistoryText,
            ),
        ];
        for (entity, id) in inputs {
            self.subs.push(
                cx.subscribe(&entity, move |this, _state, ev: &InputEvent, cx| {
                    let blur = match ev {
                        InputEvent::Change => false,
                        InputEvent::Blur => true,
                        _ => return,
                    };
                    let wh2 = this.window_handle;
                    let _ = wh2.update(cx, |_, window, cx_app| {
                        this.apply_field(id, blur, window, cx_app)
                    });
                    cx.notify();
                }),
            );
        }

        // 模板参数组输入框 / 终结符
        for (gi, group) in self.template_vm.groups.iter().enumerate() {
            for key in ParamKey::ALL {
                let input = group.field(key).input.clone();
                let id = FieldId::TplParamText(gi, key);
                self.subs.push(
                    cx.subscribe(&input, move |this, _state, ev: &InputEvent, cx| {
                        let blur = match ev {
                            InputEvent::Change => false,
                            InputEvent::Blur => true,
                            _ => return,
                        };
                        let wh2 = this.window_handle;
                        let _ = wh2.update(cx, |_, window, cx_app| {
                            this.apply_field(id, blur, window, cx_app)
                        });
                        cx.notify();
                    }),
                );
            }
            let stops = group.stops.clone();
            self.subs.push(
                cx.subscribe(&stops, move |this, _state, ev: &InputEvent, cx| {
                    if let InputEvent::Change = ev {
                        let text = this.template_vm.groups[gi]
                            .stops
                            .read(cx)
                            .value()
                            .to_string();
                        if let Some(d) = &mut this.template_draft {
                            tpl_params_mut(d, gi).stops = parse_stops(&text);
                        }
                        cx.notify();
                    }
                }),
            );
        }

        // 模型面板数字输入
        let comm_inputs: [(Entity<InputState>, FieldId); 3] = [
            (self.comm_vm.gpu.input.clone(), FieldId::CommGpuText),
            (self.comm_vm.ctx.input.clone(), FieldId::CommCtxText),
            (
                self.settings_vm.concurrency.input.clone(),
                FieldId::SetConcurrencyText,
            ),
        ];
        for (entity, id) in comm_inputs {
            self.subs.push(
                cx.subscribe(&entity, move |this, _state, ev: &InputEvent, cx| {
                    let blur = match ev {
                        InputEvent::Change => false,
                        InputEvent::Blur => true,
                        _ => return,
                    };
                    let wh2 = this.window_handle;
                    let _ = wh2.update(cx, |_, window, cx_app| {
                        this.apply_field(id, blur, window, cx_app)
                    });
                    cx.notify();
                }),
            );
        }

        // 手动翻译参数
        for key in ParamKey::ALL {
            let input = self.manual.params.field(key).input.clone();
            let id = FieldId::ManualParamText(key);
            self.subs.push(
                cx.subscribe(&input, move |this, _state, ev: &InputEvent, cx| {
                    let blur = match ev {
                        InputEvent::Change => false,
                        InputEvent::Blur => true,
                        _ => return,
                    };
                    let wh2 = this.window_handle;
                    let _ = wh2.update(cx, |_, window, cx_app| {
                        this.apply_field(id, blur, window, cx_app)
                    });
                    cx.notify();
                }),
            );
        }

        // 滑杆
        let sliders: Vec<(Entity<SliderState>, FieldId)> = vec![
            (
                self.settings_vm.retry.slider.clone(),
                FieldId::SetRetrySlider,
            ),
            (
                self.settings_vm.concurrency.slider.clone(),
                FieldId::SetConcurrencySlider,
            ),
            (
                self.template_vm.history.slider.clone(),
                FieldId::TplHistorySlider,
            ),
            (self.comm_vm.gpu.slider.clone(), FieldId::CommGpuSlider),
            (self.comm_vm.ctx.slider.clone(), FieldId::CommCtxSlider),
        ];
        let mut sliders = sliders;
        for (gi, group) in self.template_vm.groups.iter().enumerate() {
            for key in ParamKey::ALL {
                sliders.push((
                    group.field(key).slider.clone(),
                    FieldId::TplParamSlider(gi, key),
                ));
            }
        }
        for key in ParamKey::ALL {
            sliders.push((
                self.manual.params.field(key).slider.clone(),
                FieldId::ManualParamSlider(key),
            ));
        }
        for (entity, id) in sliders {
            self.subs.push(
                cx.subscribe(&entity, move |this, _state, ev: &SliderEvent, cx| {
                    let v = match ev {
                        SliderEvent::Change(v) | SliderEvent::Release(v) => v.end() as f64,
                    };
                    let wh2 = this.window_handle;
                    let _ = wh2.update(cx, |_, window, cx_app| {
                        this.apply_slider(id, v, window, cx_app)
                    });
                    cx.notify();
                }),
            );
        }

        // 下拉
        let selects: Vec<(Entity<SelectState<SearchableVec<String>>>, SelId)> = vec![
            (self.settings_vm.sel_mtool.clone(), SelId::SettingsMtool),
            (self.settings_vm.sel_tpp.clone(), SelId::SettingsTpp),
            (self.settings_vm.sel_srt.clone(), SelId::SettingsSrt),
            (self.settings_vm.sel_txt.clone(), SelId::SettingsTxt),
            (self.template_vm.sel_config.clone(), SelId::TplConfig),
            (self.template_vm.sel_dic.clone(), SelId::TplDic),
            (self.template_vm.sel_prompt.clone(), SelId::TplPrompt),
            (self.template_vm.sel_replace.clone(), SelId::TplReplace),
            (self.template_vm.sel_clean.clone(), SelId::TplClean),
            (self.template_vm.sel_verify.clone(), SelId::TplVerify),
            (self.comm_vm.sel_mode.clone(), SelId::CommMode),
            (self.comm_vm.sel_instruct.clone(), SelId::CommInstruct),
            (self.comm_vm.sel_preset.clone(), SelId::CommPreset),
        ];
        for (entity, id) in selects {
            self.subs.push(cx.subscribe(
                &entity,
                move |this, _state, ev: &SelectEvent<SearchableVec<String>>, cx| {
                    if let SelectEvent::Confirm(Some(v)) = ev {
                        let value = v.clone();
                        let wh2 = this.window_handle;
                        let _ = wh2.update(cx, |_, window, cx_app| {
                            this.on_select_confirm(id, value, window, cx_app)
                        });
                        cx.notify();
                    }
                },
            ));
        }

        // 后台事件泵
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let ok = this
                    .update(cx, |this, cx| {
                        this.tick(cx);
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        // 供外部持有窗口句柄（避免未使用警告）
        let _ = wh;
        let _ = window;
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        // 延迟到首帧后再打开首次启动声明（此时窗口 Root 已初始化）。
        if self.pending_statement {
            self.pending_statement = false;
            let wh = self.window_handle;
            let _ = wh.update(cx, |_, window, cx_app| {
                self.open_statement_dialog(window, cx_app);
            });
        }

        // 让模型条 / 手动翻译可用性实时反映表单编辑
        self.refresh_comm_current(cx);

        // 托盘事件（Windows）：双击恢复窗口，右键菜单「退出」。
        let tray_signals = self
            .tray
            .as_ref()
            .map(crate::platform::poll_tray)
            .unwrap_or_default();
        if !tray_signals.is_empty() {
            let wh = self.window_handle;
            for sig in tray_signals {
                match sig {
                    crate::platform::TraySignal::Show => {
                        let _ = wh.update(cx, |_, window, _| crate::platform::show_window(window));
                    }
                    crate::platform::TraySignal::Quit => {
                        let _ = wh.update(cx, |_, window, cx_app| self.quit_app(window, cx_app));
                        return;
                    }
                }
            }
        }
        let mut msgs: Vec<BgMsg> = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(m) => msgs.push(m),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        let due_poll = self.last_template_scan.elapsed() >= Duration::from_secs(1);
        if msgs.is_empty() && !due_poll {
            return;
        }
        if due_poll {
            self.last_template_scan = Instant::now();
        }
        let wh = self.window_handle;
        let _ = wh.update(cx, |_, window, cx_app| {
            for m in msgs {
                self.handle_bg(m, window, cx_app);
            }
            if due_poll {
                self.poll_templates(window, cx_app);
            }
        });
        cx.notify();
    }

    fn handle_bg(&mut self, msg: BgMsg, window: &mut Window, cx: &mut App) {
        match msg {
            BgMsg::Engine { dic, ev } => self.on_engine_event(&dic, ev, window, cx),
            BgMsg::Manual(res) => {
                self.manual.busy = false;
                match res {
                    Ok((out, _speed)) => {
                        self.manual.output = out;
                        self.manual.error = None;
                    }
                    Err(err) => {
                        self.manual.error = Some(err);
                    }
                }
            }
        }
    }

    // ───────────────────────────── 日志 ─────────────────────────────

    pub fn log(&mut self, msg: impl Into<String>) {
        let raw: String = msg.into();
        let mut msg = raw;
        // 统一时间戳格式为 `[yyyy-MM-dd HH:mm:ss]`
        if let Some(end) = msg.find(']') {
            if msg.starts_with('[') && end <= 26 {
                let inner = msg[1..end].replace('/', "-");
                let rest = msg[end + 1..].to_string();
                msg = format!("[{inner}]{rest}");
            }
        }
        let (stamp, body) = if msg.starts_with('[') {
            match msg.find(']') {
                Some(end) => (msg[1..end].to_string(), msg[end + 1..].to_string()),
                None => (now_stamp(), msg.clone()),
            }
        } else {
            (now_stamp(), msg.clone())
        };
        self.logs.push_back(LogLine { stamp, msg: body });
        while self.logs.len() > 200 {
            self.logs.pop_front();
        }
        if self.active == ActiveView::Logs && self.log_follow {
            self.log_scroll.scroll_to_bottom();
        }
    }

    pub fn clear_logs(&mut self) {
        self.logs.clear();
        self.logs_copied = false;
        self.logs_copy_seq = self.logs_copy_seq.wrapping_add(1);
    }

    /// 一键复制全部日志到系统剪贴板，并让按钮短暂显示「已复制」。
    pub fn copy_all_logs(&mut self, cx: &mut App) {
        let text = logs_to_text(&self.logs);
        if text.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.logs_copied = true;
        self.logs_copy_seq = self.logs_copy_seq.wrapping_add(1);
        let seq = self.logs_copy_seq;
        let exec = cx.background_executor().clone();
        let weak = self.self_weak.clone();
        cx.spawn(async move |cx| {
            exec.timer(Duration::from_millis(1600)).await;
            let _ = weak.update(cx, |this, cx| {
                if this.logs_copy_seq == seq {
                    this.logs_copied = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // ───────────────────────────── 视图切换 ─────────────────────────────

    pub fn set_view(&mut self, view: ActiveView, window: &mut Window, cx: &mut App) {
        if self.active == view {
            self.show_new_menu = false;
            return;
        }
        // 离开设置视图：未应用的改动丢弃。
        if self.active == ActiveView::Settings && view != ActiveView::Settings {
            self.settings_draft = None;
        }
        self.active = view;
        self.show_new_menu = false;
        match view {
            ActiveView::Settings => self.ensure_settings_draft(window, cx),
            ActiveView::Templates => {
                self.ensure_template_view(window, cx);
            }
            ActiveView::Logs => {
                self.log_follow = true;
                self.log_scroll.scroll_to_bottom();
            }
            _ => {}
        }
    }

    // ───────────────────────────── 任务创建与删除 ─────────────────────────────

    pub fn add_task_from_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut App) {
        if path.is_dir() {
            match Task::create_from_folder(&path, &self.config.set) {
                Ok(task) => {
                    self.log(format!("已添加任务[{}]", task.file_name));
                    self.store.add(task);
                }
                Err(e) => self.message_dialog("错误", e.message(), true, window, cx),
            }
            return;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "json" | "srt" | "txt") {
            return;
        }
        match Task::create_from_file(&path, &self.config.set) {
            Ok(task) => {
                self.log(format!("已添加任务[{}]", task.file_name));
                self.store.add(task);
            }
            Err(e) => self.message_dialog("错误", e.message(), true, window, cx),
        }
    }

    /// 拖放：切到未完成任务视图并逐个创建任务；不支持的类型忽略。
    pub fn drop_paths(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut App) {
        self.drag_hover = false;
        self.set_view(ActiveView::Translating, window, cx);
        for p in paths {
            self.add_task_from_path(p, window, cx);
        }
    }

    pub fn remove_task_now(&mut self, dic: &str, window: &mut Window, cx: &mut App) {
        // 正在运行的任务先取消，等引擎线程退出后再删目录。
        if self.active_job.as_ref().map(|j| j.dic.as_str()) == Some(dic) {
            if let Some(job) = &self.active_job {
                job.cancel.cancel();
            }
            self.pending_remove = Some(dic.to_string());
            return;
        }
        let name = self
            .store
            .find(dic)
            .map(|t| t.file_name.clone())
            .unwrap_or_default();
        match self.store.remove(dic) {
            Ok(()) => self.log(format!("已删除任务[{}]", name)),
            Err(e) => {
                self.log(format!("清除任务[{}]失败：{}", name, e.message()));
                self.message_dialog("错误", "清除任务失败，请尝试手动删除", true, window, cx);
            }
        }
    }

    pub fn open_task_folder(&mut self, dic: &str, window: &mut Window, cx: &mut App) {
        let Some(task) = self.store.find(dic) else {
            return;
        };
        let dir = task.dir();
        let name = task.file_name.clone();
        if !dir.is_dir() {
            let msg = format!(
                "任务[{}]文件夹已被删除，无法打开文件夹，此任务将被删除",
                name
            );
            self.message_dialog("错误", msg, true, window, cx);
            self.remove_task_now(dic, window, cx);
            return;
        }
        if let Err(e) = fs_util::open_in_file_manager(&dir) {
            self.log(format!("打开文件夹失败：{}", e.message()));
        }
    }

    // ───────────────────────────── 任务控制 ─────────────────────────────

    fn need_llama_loaded(&self) -> bool {
        let cfg = self.current_comm_config();
        cfg.communicator_type == CommunicatorType::Llama && !self.comm_loaded
    }

    /// 当前表单对应的通讯器配置（实时读取界面控件）。
    pub fn current_comm_config(&self) -> CommunicatorConfig {
        self.comm_current.clone()
    }

    pub fn refresh_comm_current(&mut self, cx: &App) {
        let mut cfg = self.comm_vm.read_form(&self.comm, cx);
        cfg.model_path = self.comm.model_path.clone();
        cfg.flash_attention = self.comm.flash_attention;
        cfg.auto_load_model = self.comm.auto_load_model;
        self.comm_current = cfg;
    }

    /// 模型面板的「接口类型」按钮直接切换通讯器类型。
    pub fn set_comm_mode(&mut self, value: &str, window: &mut Window, cx: &mut App) {
        select_value(&self.comm_vm.sel_mode, value, window, cx);
        self.on_select_confirm(SelId::CommMode, value.to_string(), window, cx);
    }

    pub fn start_task(&mut self, dic: &str, window: &mut Window, cx: &mut App) {
        if self.need_llama_loaded() {
            self.message_dialog("提示", "请先加载模型", true, window, cx);
            return;
        }
        self.start_task_inner(dic, true, window, cx);
    }

    fn start_task_inner(&mut self, dic: &str, show_error: bool, window: &mut Window, cx: &mut App) {
        let Some(task) = self.store.find(dic).cloned() else {
            return;
        };

        // 已有任务在跑：排队等待。
        if self.active_job.is_some() {
            if matches!(task.state, TaskState::Initialized | TaskState::Pause) {
                if let Some(t) = self.store.find_mut(dic) {
                    t.state = TaskState::WaitTranslate;
                    let _ = t.save_config();
                }
            }
            return;
        }

        self.refresh_comm_current(cx);
        let cfg = RunConfig::from_task(&task, &self.config.set, &self.comm_current);
        let cfg = match cfg {
            Ok(c) => c,
            Err(e) => {
                let msg = e.message();
                if msg.contains("文件夹已被删除") {
                    self.log(msg.clone());
                    self.remove_task_now(dic, window, cx);
                    return;
                }
                if show_error {
                    self.message_dialog("错误", msg, true, window, cx);
                }
                return;
            }
        };

        let cancel = CancelFlag::new();
        let tx = self.tx.clone();
        let dic_owned = dic.to_string();
        let dic_for_ev = dic_owned.clone();
        runner::spawn(cfg, cancel.clone(), move |ev| {
            if let Ok(sender) = tx.lock() {
                let _ = sender.send(BgMsg::Engine {
                    dic: dic_for_ev.clone(),
                    ev,
                });
            }
        });
        self.active_job = Some(ActiveJob {
            dic: dic_owned.clone(),
            cancel,
        });
        self.store.active = Some(dic_owned.clone());
        self.log(format!("开始任务[{}]", task.file_name));
    }

    pub fn pause_task(&mut self, dic: &str, cx: &mut App) {
        let is_active = self.active_job.as_ref().map(|j| j.dic.as_str()) == Some(dic);
        if is_active {
            if let Some(job) = &self.active_job {
                job.cancel.cancel();
            }
            if let Some(t) = self.store.find_mut(dic) {
                match t.state {
                    TaskState::Cleaning | TaskState::Translating => {
                        t.state = TaskState::WaitPause;
                    }
                    _ => {
                        t.state = TaskState::Pause;
                    }
                }
                let _ = t.save_config();
            }
        } else if let Some(t) = self.store.find_mut(dic) {
            if t.state != TaskState::Pause && !t.is_running() {
                t.state = TaskState::Pause;
                t.speed = 0.0;
                let _ = t.save_config();
            }
        }
        let _ = cx;
    }

    pub fn start_all(&mut self, window: &mut Window, cx: &mut App) {
        if self.store.unfinished.is_empty() {
            return;
        }
        if self.need_llama_loaded() {
            self.message_dialog("提示", "请先加载模型", true, window, cx);
            return;
        }
        let dics: Vec<(String, TaskState)> = self
            .store
            .unfinished
            .iter()
            .map(|t| (t.dic_name.clone(), t.state))
            .collect();
        let mut started_any = false;
        for (dic, state) in dics {
            if self.active_job.is_none()
                && !started_any
                && matches!(
                    state,
                    TaskState::Initialized | TaskState::Pause | TaskState::WaitTranslate
                )
            {
                started_any = true;
                self.start_task_inner(&dic, false, window, cx);
            } else if matches!(state, TaskState::Initialized | TaskState::Pause) {
                if let Some(t) = self.store.find_mut(&dic) {
                    t.state = TaskState::WaitTranslate;
                    let _ = t.save_config();
                }
            }
        }
    }

    pub fn pause_all(&mut self, cx: &mut App) {
        let dic_list: Vec<String> = self
            .store
            .unfinished
            .iter()
            .map(|t| t.dic_name.clone())
            .collect();
        for dic in dic_list {
            let is_active = self.active_job.as_ref().map(|j| j.dic.as_str()) == Some(dic.as_str());
            if is_active {
                self.pause_task(&dic, cx);
            } else if let Some(t) = self.store.find_mut(&dic) {
                if matches!(t.state, TaskState::WaitTranslate | TaskState::Initialized) {
                    t.state = TaskState::Pause;
                    t.speed = 0.0;
                    let _ = t.save_config();
                }
            }
        }
    }

    pub fn retry_failed(&mut self, dic: &str, window: &mut Window, cx: &mut App) {
        if self.need_llama_loaded() {
            self.message_dialog("提示", "请先加载模型", true, window, cx);
            return;
        }
        let Some(task) = self.store.find(dic).cloned() else {
            return;
        };
        let failed = paths::task_file(dic, task.kind, GenFile::Failed);
        if failed.exists() {
            let _ = std::fs::remove_file(&failed);
        }
        if let Some(t) = self.store.find_mut(dic) {
            t.state = TaskState::Pause;
            let _ = t.save_config();
        }
        self.start_task_inner(dic, true, window, cx);
    }

    /// 点击合并按钮：存在失败内容时先确认。
    pub fn request_merge(&mut self, dic: &str, window: &mut Window, cx: &mut App) {
        let Some(task) = self.store.find(dic).cloned() else {
            return;
        };
        if task.has_failed_data() {
            let msg = "当前翻译存在翻译失败内容\n[点击确认]:继续合并，把[翻译失败]中的内容合并到结果中\n[点击取消]:暂停合并，手动翻译[翻译失败]中的内容";
            let root = self.self_weak.clone();
            let root_cancel = self.self_weak.clone();
            let dic_confirm = dic.to_string();
            let dic_cancel = dic.to_string();
            self.message_two_dialog(
                "提示",
                msg,
                "确认",
                "取消",
                window,
                cx,
                move |window, cx| {
                    let dic = dic_confirm.clone();
                    let _ = root.update(cx, |this, cx| {
                        this.do_merge(&dic, window, cx);
                        cx.notify();
                    });
                },
                move |window, cx| {
                    let dic = dic_cancel.clone();
                    let _ = root_cancel.update(cx, |this, cx| {
                        this.open_task_folder(&dic, window, cx);
                        cx.notify();
                    });
                },
            );
        } else {
            self.do_merge(dic, window, cx);
        }
    }

    pub fn do_merge(&mut self, dic: &str, window: &mut Window, cx: &mut App) {
        let Some(task) = self.store.find(dic).cloned() else {
            return;
        };
        if !task.dir().is_dir() {
            self.log(format!(
                "任务[{}]文件夹已被删除，无法打开文件夹，此任务将被删除",
                task.file_name
            ));
            self.remove_task_now(dic, window, cx);
            return;
        }
        let result = (|| -> Result<(), String> {
            let mut data = AnyData::load(task.kind, dic).map_err(|e| e.message())?;
            data.merge(&task.file_name).map_err(|e| e.message())?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                if let Some(t) = self.store.find_mut(dic) {
                    t.state = TaskState::Completed;
                    t.progress = 100.0;
                    t.speed = 0.0;
                    let _ = t.save_config();
                }
                self.store.mark_completed(dic);
                self.log(format!("任务[{}]合并完成", task.file_name));
            }
            Err(msg) => {
                self.log(format!("合并失败：{msg}"));
                self.message_dialog("错误", msg, true, window, cx);
            }
        }
    }

    fn on_engine_event(&mut self, dic: &str, ev: EngineEvent, window: &mut Window, cx: &mut App) {
        match ev {
            EngineEvent::Log(msg) => self.log(msg),
            EngineEvent::State(state) => {
                if let Some(t) = self.store.find_mut(dic) {
                    t.state = state;
                    if matches!(
                        state,
                        TaskState::Cleaning | TaskState::Translating | TaskState::Merging
                    ) {
                        t.speed = 0.0;
                    }
                }
            }
            EngineEvent::Progress(p) => {
                if let Some(t) = self.store.find_mut(dic) {
                    t.progress = p;
                }
            }
            EngineEvent::Speed(s) => {
                if let Some(t) = self.store.find_mut(dic) {
                    t.speed = s;
                }
            }
            EngineEvent::Done(outcome) => self.on_engine_done(dic, outcome, window, cx),
        }
    }

    fn on_engine_done(&mut self, dic: &str, outcome: Outcome, window: &mut Window, cx: &mut App) {
        let user_cancelled = matches!(
            &outcome,
            Outcome::Paused {
                user_cancelled: true,
                ..
            }
        );
        self.active_job = None;
        self.store.active = None;
        let file_name = self
            .store
            .find(dic)
            .map(|t| t.file_name.clone())
            .unwrap_or_default();

        // 待删除的运行中任务：引擎退出后再删。
        if self.pending_remove.as_deref() == Some(dic) {
            self.pending_remove = None;
            let _ = self.store.remove(dic);
            self.log(format!("已删除任务[{}]", file_name));
            return;
        }

        match outcome {
            Outcome::Completed => {
                if let Some(t) = self.store.find_mut(dic) {
                    t.speed = 0.0;
                    t.state = TaskState::Completed;
                    t.progress = 100.0;
                    let _ = t.save_config();
                }
                self.store.mark_completed(dic);
            }
            Outcome::NeedMerge => {
                if let Some(t) = self.store.find_mut(dic) {
                    t.state = TaskState::WaitMerge;
                    t.speed = 0.0;
                    let _ = t.save_config();
                }
            }
            Outcome::Paused { message, .. } => {
                if let Some(t) = self.store.find_mut(dic) {
                    t.state = TaskState::Pause;
                    t.speed = 0.0;
                    let _ = t.save_config();
                }
                if !message.is_empty() {
                    self.log(message);
                }
            }
            Outcome::Failed(msg) => {
                if let Some(t) = self.store.find_mut(dic) {
                    t.state = TaskState::Pause;
                    t.speed = 0.0;
                    let _ = t.save_config();
                }
                self.log(msg.clone());
                self.message_dialog("错误", msg, true, window, cx);
            }
        }

        // 自动开始下一个等待中的任务。
        let next = self
            .store
            .unfinished
            .iter()
            .find(|t| t.state == TaskState::WaitTranslate)
            .map(|t| t.dic_name.clone());
        if let Some(next_dic) = next {
            if !self.need_llama_loaded() {
                self.start_task_inner(&next_dic, true, window, cx);
            }
        } else if self.config.set.auto_shutdown && !user_cancelled {
            // 仅 Windows 生效；其余平台忽略。
            #[cfg(target_os = "windows")]
            {
                let _ = std::process::Command::new("shutdown")
                    .args(["/s", "/f", "/t", "0"])
                    .spawn();
            }
            #[cfg(not(target_os = "windows"))]
            {
                self.log("全部任务已完成（自动关机仅在 Windows 生效）");
            }
        }
    }

    // ───────────────────────────── 字段事件 ─────────────────────────────

    fn apply_field(&mut self, id: FieldId, blur: bool, window: &mut Window, cx: &mut App) {
        match id {
            FieldId::SetRetryText => {
                let text = self.settings_vm.retry.input_text(cx);
                if blur {
                    if let Some(d) = &self.settings_draft {
                        let v = SPEC_RETRY_TIMES.clamp(d.retry_times() as f64);
                        self.settings_vm.retry.sync(v, window, cx);
                    }
                } else if let Some(v) = parse_f64(&text) {
                    let v = SPEC_RETRY_TIMES.clamp(v);
                    if let Some(d) = &mut self.settings_draft {
                        d.translate_failed_times = v.round() as u32;
                    }
                    self.settings_vm.retry.sync_slider_only(v, window, cx);
                }
            }
            FieldId::SetRetrySlider => {
                let v = self.settings_vm.retry.slider.read(cx).value();
                let v = SPEC_RETRY_TIMES.clamp(v.end() as f64);
                if let Some(d) = &mut self.settings_draft {
                    d.translate_failed_times = v.round() as u32;
                }
                self.settings_vm.retry.sync_input_only(v, window, cx);
            }
            FieldId::SetConcurrencyText => {
                let text = self.settings_vm.concurrency.input_text(cx);
                if blur {
                    if let Some(d) = &self.settings_draft {
                        let v = SPEC_CONCURRENCY.clamp(d.worker_count() as f64);
                        self.settings_vm.concurrency.sync(v, window, cx);
                    }
                } else if let Some(v) = parse_f64(&text) {
                    let v = SPEC_CONCURRENCY.clamp(v);
                    if let Some(d) = &mut self.settings_draft {
                        d.max_workers = v.round() as u32;
                    }
                    self.settings_vm
                        .concurrency
                        .sync_slider_only(v, window, cx);
                }
            }
            FieldId::SetConcurrencySlider => {
                let v = self.settings_vm.concurrency.slider.read(cx).value();
                let v = SPEC_CONCURRENCY.clamp(v.end() as f64);
                if let Some(d) = &mut self.settings_draft {
                    d.max_workers = v.round() as u32;
                }
                self.settings_vm
                    .concurrency
                    .sync_input_only(v, window, cx);
            }
            FieldId::TplHistoryText => {
                let text = self.template_vm.history.input_text(cx);
                if blur {
                    if let Some(d) = &self.template_draft {
                        let v = SPEC_HISTORY.clamp(d.history_count as f64);
                        self.template_vm.history.sync(v, window, cx);
                    }
                } else if let Some(v) = parse_f64(&text) {
                    let v = SPEC_HISTORY.clamp(v);
                    if let Some(d) = &mut self.template_draft {
                        d.history_count = v.round() as i32;
                    }
                    self.template_vm.history.sync_slider_only(v, window, cx);
                }
            }
            FieldId::TplHistorySlider => {
                let v = self.template_vm.history.slider.read(cx).value();
                let v = SPEC_HISTORY.clamp(v.end() as f64);
                if let Some(d) = &mut self.template_draft {
                    d.history_count = v.round() as i32;
                }
                self.template_vm.history.sync_input_only(v, window, cx);
            }
            FieldId::TplStops(_) => {}
            FieldId::TplParamText(gi, key) => {
                let field = self.template_vm.groups[gi].field(key);
                let text = field.input_text(cx);
                let spec = key.spec();
                if blur {
                    if let Some(d) = &self.template_draft {
                        let v = spec.clamp(key.get(tpl_params(d, gi)));
                        field.sync(v, window, cx);
                    }
                } else if let Some(v) = parse_f64(&text) {
                    let v = spec.clamp(v);
                    if let Some(d) = &mut self.template_draft {
                        key.set(tpl_params_mut(d, gi), v);
                    }
                    field.sync_slider_only(v, window, cx);
                }
            }
            FieldId::TplParamSlider(gi, key) => {
                let field = self.template_vm.groups[gi].field(key);
                let v = key.spec().clamp(field.slider.read(cx).value().end() as f64);
                if let Some(d) = &mut self.template_draft {
                    key.set(tpl_params_mut(d, gi), v);
                }
                field.sync_input_only(v, window, cx);
            }
            FieldId::CommGpuText => {
                let text = self.comm_vm.gpu.input_text(cx);
                if blur {
                    let v = SPEC_GPU_LAYERS.clamp(
                        parse_f64(&text).unwrap_or(self.comm_current.gpu_layer_count as f64),
                    );
                    self.comm_vm.gpu.sync(v, window, cx);
                } else if let Some(v) = parse_f64(&text) {
                    let v = SPEC_GPU_LAYERS.clamp(v);
                    self.comm_vm.gpu.sync_slider_only(v, window, cx);
                }
            }
            FieldId::CommGpuSlider => {
                let v = self.comm_vm.gpu.slider.read(cx).value();
                let v = SPEC_GPU_LAYERS.clamp(v.end() as f64);
                self.comm_vm.gpu.sync_input_only(v, window, cx);
            }
            FieldId::CommCtxText => {
                let text = self.comm_vm.ctx.input_text(cx);
                if blur {
                    let v = SPEC_CONTEXT_SIZE.clamp(parse_f64(&text).unwrap_or(2048.0));
                    self.comm_vm.ctx.sync(v, window, cx);
                } else if let Some(v) = parse_f64(&text) {
                    let v = SPEC_CONTEXT_SIZE.clamp(v);
                    self.comm_vm.ctx.sync_slider_only(v, window, cx);
                }
            }
            FieldId::CommCtxSlider => {
                let v = self.comm_vm.ctx.slider.read(cx).value();
                let v = SPEC_CONTEXT_SIZE.clamp(v.end() as f64);
                self.comm_vm.ctx.sync_input_only(v, window, cx);
            }
            FieldId::ManualParamText(key) => {
                let field = self.manual.params.field(key);
                let text = field.input_text(cx);
                let spec = key.spec();
                if blur {
                    let v = spec.clamp(parse_f64(&text).unwrap_or(spec.min));
                    field.sync(v, window, cx);
                } else if let Some(v) = parse_f64(&text) {
                    let v = spec.clamp(v);
                    field.sync_slider_only(v, window, cx);
                }
            }
            FieldId::ManualParamSlider(key) => {
                let field = self.manual.params.field(key);
                let v = key.spec().clamp(field.slider.read(cx).value().end() as f64);
                field.sync_input_only(v, window, cx);
            }
        }
    }

    fn apply_slider(&mut self, id: FieldId, value: f64, window: &mut Window, cx: &mut App) {
        match id {
            FieldId::SetRetrySlider => {
                let v = SPEC_RETRY_TIMES.clamp(value);
                if let Some(d) = &mut self.settings_draft {
                    d.translate_failed_times = v.round() as u32;
                }
                self.settings_vm.retry.sync_input_only(v, window, cx);
            }
            FieldId::SetConcurrencySlider => {
                let v = SPEC_CONCURRENCY.clamp(value);
                if let Some(d) = &mut self.settings_draft {
                    d.max_workers = v.round() as u32;
                }
                self.settings_vm
                    .concurrency
                    .sync_input_only(v, window, cx);
            }
            FieldId::TplHistorySlider => {
                let v = SPEC_HISTORY.clamp(value);
                if let Some(d) = &mut self.template_draft {
                    d.history_count = v.round() as i32;
                }
                self.template_vm.history.sync_input_only(v, window, cx);
            }
            FieldId::TplParamSlider(gi, key) => {
                let v = key.spec().clamp(value);
                if let Some(d) = &mut self.template_draft {
                    key.set(tpl_params_mut(d, gi), v);
                }
                self.template_vm.groups[gi]
                    .field(key)
                    .sync_input_only(v, window, cx);
            }
            FieldId::CommGpuSlider => {
                let v = SPEC_GPU_LAYERS.clamp(value);
                self.comm_vm.gpu.sync_input_only(v, window, cx);
            }
            FieldId::CommCtxSlider => {
                let v = SPEC_CONTEXT_SIZE.clamp(value);
                self.comm_vm.ctx.sync_input_only(v, window, cx);
            }
            FieldId::ManualParamSlider(key) => {
                let v = key.spec().clamp(value);
                self.manual.params.field(key).sync_input_only(v, window, cx);
            }
            _ => {}
        }
    }

    fn on_select_confirm(&mut self, id: SelId, value: String, window: &mut Window, cx: &mut App) {
        match id {
            SelId::SettingsMtool => {
                if let Some(d) = &mut self.settings_draft {
                    d.default_template_mtool = value;
                }
            }
            SelId::SettingsTpp => {
                if let Some(d) = &mut self.settings_draft {
                    d.default_template_tpp = value;
                }
            }
            SelId::SettingsSrt => {
                if let Some(d) = &mut self.settings_draft {
                    d.default_template_srt = value;
                }
            }
            SelId::SettingsTxt => {
                if let Some(d) = &mut self.settings_draft {
                    d.default_template_txt = value;
                }
            }
            SelId::TplConfig => {
                self.load_template_draft(&value, window, cx);
            }
            SelId::TplDic => {
                let Some(dic) = self.templates.dic(&value).cloned() else {
                    return;
                };
                if let Some(d) = &mut self.template_draft {
                    d.template_dic = Some(value);
                    let first = |items: &[TemplateItem]| items.first().map(|t| t.name.clone());
                    let prompt_names: Vec<String> =
                        dic.prompt.iter().map(|t| t.name.clone()).collect();
                    let replace_names: Vec<String> =
                        dic.replace.iter().map(|t| t.name.clone()).collect();
                    let clean_names: Vec<String> =
                        dic.clean.iter().map(|t| t.name.clone()).collect();
                    let verify_names: Vec<String> =
                        dic.verification.iter().map(|t| t.name.clone()).collect();
                    d.prompt_template = first(&dic.prompt);
                    d.replace_template = first(&dic.replace);
                    d.clean_template = first(&dic.clean);
                    d.verification_template = first(&dic.verification);
                    set_select_items(
                        &self.template_vm.sel_prompt,
                        prompt_names,
                        d.prompt_template.as_deref(),
                        window,
                        cx,
                    );
                    set_select_items(
                        &self.template_vm.sel_replace,
                        replace_names,
                        d.replace_template.as_deref(),
                        window,
                        cx,
                    );
                    set_select_items(
                        &self.template_vm.sel_clean,
                        clean_names,
                        d.clean_template.as_deref(),
                        window,
                        cx,
                    );
                    set_select_items(
                        &self.template_vm.sel_verify,
                        verify_names,
                        d.verification_template.as_deref(),
                        window,
                        cx,
                    );
                }
            }
            SelId::TplPrompt => {
                if let Some(d) = &mut self.template_draft {
                    d.prompt_template = Some(value);
                }
            }
            SelId::TplReplace => {
                if let Some(d) = &mut self.template_draft {
                    d.replace_template = Some(value);
                }
            }
            SelId::TplClean => {
                if let Some(d) = &mut self.template_draft {
                    d.clean_template = Some(value);
                }
            }
            SelId::TplVerify => {
                if let Some(d) = &mut self.template_draft {
                    d.verification_template = Some(value);
                }
            }
            SelId::CommMode => {
                self.comm.communicator_type = if value == MODE_BUILTIN {
                    CommunicatorType::Llama
                } else {
                    CommunicatorType::OpenAi
                };
                self.refresh_comm_current(cx);
            }
            SelId::CommInstruct => {
                if self.comm_vm_gpu_sync_needed() {
                    let _ = window;
                }
                self.comm.instruct_template_name = Some(value);
            }
            SelId::CommPreset => {
                self.select_comm_preset(&value, window, cx);
            }
        }
    }

    fn comm_vm_gpu_sync_needed(&self) -> bool {
        false
    }

    fn template_vm_snapshot(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .templates
            .template_configs
            .iter()
            .map(|t| t.name.clone())
            .collect();
        v.push("|".into());
        v.extend(self.templates.template_dics.iter().map(|d| d.name.clone()));
        v.push("|".into());
        v.extend(self.templates.instructs.iter().map(|t| t.name.clone()));
        v.push("|".into());
        v.extend(self.templates.communicators.iter().map(|t| t.name.clone()));
        v
    }

    fn poll_templates(&mut self, window: &mut Window, cx: &mut App) {
        self.templates = TemplateStore::scan();
        let new_snapshot = self.template_vm_snapshot();
        if new_snapshot == self.last_template_snapshot {
            return;
        }
        self.last_template_snapshot = new_snapshot;
        self.apply_template_scan(window, cx);
    }

    fn apply_template_scan(&mut self, window: &mut Window, cx: &mut App) {
        let config_names: Vec<String> = self
            .templates
            .template_configs
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let instruct_names: Vec<String> = self
            .templates
            .instructs
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let preset_names: Vec<String> = self
            .templates
            .communicators
            .iter()
            .map(|t| t.name.clone())
            .collect();

        // 设置视图的四个默认模板下拉
        let cur = self
            .settings_draft
            .clone()
            .unwrap_or_else(|| self.config.set.clone());
        let pairs: [(&Entity<SelectState<SearchableVec<String>>>, &str); 4] = [
            (&self.settings_vm.sel_mtool, &cur.default_template_mtool),
            (&self.settings_vm.sel_tpp, &cur.default_template_tpp),
            (&self.settings_vm.sel_srt, &cur.default_template_srt),
            (&self.settings_vm.sel_txt, &cur.default_template_txt),
        ];
        for (state, keep) in pairs {
            set_select_items(state, config_names.clone(), Some(keep), window, cx);
        }

        // 模板视图配置下拉
        let keep_cfg = self.template_current.clone();
        set_select_items(
            &self.template_vm.sel_config,
            config_names.clone(),
            keep_cfg.as_deref(),
            window,
            cx,
        );
        if let Some(cur) = &self.template_current {
            if !config_names.iter().any(|n| n == cur) {
                // 当前模板被删除：回退第一项
                if let Some(first) = config_names.first().cloned() {
                    self.load_template_draft(&first, window, cx);
                } else {
                    self.template_current = None;
                    self.template_draft = None;
                    self.template_saved = None;
                }
            }
        } else if let Some(first) = config_names.first().cloned() {
            self.load_template_draft(&first, window, cx);
        } else if let Some(d) = &self.template_draft {
            // 模板目录内容变化：刷新四个规则下拉
            self.refresh_rule_selects(d, window, cx);
        }

        // 模型面板对话格式与预设下拉
        let cur_instruct = self.comm.instruct_template_name.clone();
        set_select_items(
            &self.comm_vm.sel_instruct,
            instruct_names,
            cur_instruct.as_deref(),
            window,
            cx,
        );
        let keep_preset = self.comm_preset.clone();
        set_select_items(
            &self.comm_vm.sel_preset,
            preset_names.clone(),
            keep_preset.as_deref(),
            window,
            cx,
        );
        if let Some(cur) = &self.comm_preset {
            if !preset_names.iter().any(|n| n == cur) {
                if let Some(first) = preset_names.first() {
                    let first = first.clone();
                    self.select_comm_preset(&first, window, cx);
                } else {
                    self.comm_preset = None;
                }
            }
        }
    }

    fn refresh_rule_selects(&self, d: &TemplateConfigData, window: &mut Window, cx: &mut App) {
        let Some(dic) = d
            .template_dic
            .as_ref()
            .and_then(|n| self.templates.dic(n))
            .cloned()
        else {
            return;
        };
        let names =
            |items: &[TemplateItem]| items.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        let dic_names: Vec<String> = self
            .templates
            .template_dics
            .iter()
            .map(|d| d.name.clone())
            .collect();
        set_select_items(
            &self.template_vm.sel_dic,
            dic_names,
            Some(&dic.name),
            window,
            cx,
        );
        set_select_items(
            &self.template_vm.sel_prompt,
            names(&dic.prompt),
            d.prompt_template.as_deref(),
            window,
            cx,
        );
        set_select_items(
            &self.template_vm.sel_replace,
            names(&dic.replace),
            d.replace_template.as_deref(),
            window,
            cx,
        );
        set_select_items(
            &self.template_vm.sel_clean,
            names(&dic.clean),
            d.clean_template.as_deref(),
            window,
            cx,
        );
        set_select_items(
            &self.template_vm.sel_verify,
            names(&dic.verification),
            d.verification_template.as_deref(),
            window,
            cx,
        );
    }

    // ───────────────────────────── 设置视图 ─────────────────────────────

    pub fn ensure_settings_draft(&mut self, window: &mut Window, cx: &mut App) {
        if self.settings_draft.is_none() {
            let draft = self.config.set.clone();
            self.settings_draft = Some(draft.clone());
            self.settings_vm.sync(&draft, window, cx);
        }
    }

    pub fn settings_dirty(&self, _cx: &App) -> bool {
        match &self.settings_draft {
            Some(d) => *d != self.config.set,
            None => false,
        }
    }

    pub fn apply_settings(&mut self, window: &mut Window, cx: &mut App) {
        let Some(draft) = self.settings_draft.clone() else {
            return;
        };
        self.config.set = draft.clone();
        match crate::engine::persist::json_save(&paths::config_path(), &self.config) {
            Ok(()) => {
                self.settings_draft = Some(draft);
                self.log("设置已保存");
            }
            Err(e) => {
                self.message_dialog(
                    "错误",
                    format!("保存设置失败：{}", e.message()),
                    true,
                    window,
                    cx,
                );
            }
        }
    }

    // ───────────────────────────── 模板视图 ─────────────────────────────

    pub fn load_initial_template(&mut self, window: &mut Window, cx: &mut App) {
        let names: Vec<String> = self
            .templates
            .template_configs
            .iter()
            .map(|t| t.name.clone())
            .collect();
        if let Some(first) = names.first().cloned() {
            self.load_template_draft(&first, window, cx);
        }
    }

    pub fn ensure_template_view(&mut self, window: &mut Window, cx: &mut App) {
        if self.template_draft.is_none() {
            let names: Vec<String> = self
                .templates
                .template_configs
                .iter()
                .map(|t| t.name.clone())
                .collect();
            if let Some(first) = names.first().cloned() {
                self.load_template_draft(&first, window, cx);
            }
        }
    }

    pub fn load_template_draft(&mut self, name: &str, window: &mut Window, cx: &mut App) {
        match templates::load_template_config(name) {
            Ok(data) => {
                self.template_current = Some(name.to_string());
                self.template_saved = Some(data.clone());
                self.template_draft = Some(data.clone());
                select_value(&self.template_vm.sel_config, name, window, cx);
                self.sync_template_widgets(&data, window, cx);
            }
            Err(e) => {
                self.template_current = None;
                self.template_saved = None;
                self.template_draft = None;
                self.log(format!("读取模板配置失败：{}", e.message()));
            }
        }
    }

    fn sync_template_widgets(&self, d: &TemplateConfigData, window: &mut Window, cx: &mut App) {
        self.refresh_rule_selects(d, window, cx);
        self.template_vm
            .history
            .sync(SPEC_HISTORY.clamp(d.history_count as f64), window, cx);
        self.template_vm.groups[0].sync(&d.params_first_mult, window, cx);
        self.template_vm.groups[1].sync(&d.params_first_single, window, cx);
        self.template_vm.groups[2].sync(&d.params_retry, window, cx);
    }

    pub fn template_dirty(&self) -> bool {
        match (&self.template_draft, &self.template_saved) {
            (Some(a), Some(b)) => a != b,
            _ => false,
        }
    }

    pub fn save_template(&mut self, window: &mut Window, cx: &mut App) {
        let Some(draft) = self.template_draft.clone() else {
            return;
        };
        let Some(name) = self.template_current.clone() else {
            return;
        };
        let mut data = draft;
        data.verify();
        match templates::save_template_config(&name, &data) {
            Ok(()) => {
                self.template_saved = Some(data.clone());
                self.template_draft = Some(data);
                self.log(format!("模板[{}]已保存", name));
            }
            Err(e) => {
                self.message_dialog(
                    "错误",
                    format!("保存模板失败：{}", e.message()),
                    true,
                    window,
                    cx,
                );
            }
        }
    }

    // ───────────────────────────── 通讯器 / 模型面板 ─────────────────────────────

    pub fn has_running_task(&self) -> bool {
        self.active_job.is_some()
    }

    pub fn select_comm_preset(&mut self, name: &str, window: &mut Window, cx: &mut App) {
        self.comm_preset = Some(name.to_string());
        match load_comm_config(&self.templates, Some(name)) {
            Some(cfg) => {
                self.comm = cfg.clone();
                self.comm_current = cfg.clone();
                self.comm_vm.sync_form(&cfg, window, cx);
                select_value(&self.comm_vm.sel_preset, name, window, cx);
            }
            None => {
                self.log(format!("读取加载器配置[{name}]失败"));
            }
        }
    }

    pub fn save_comm_preset(&mut self, window: &mut Window, cx: &mut App) {
        let Some(name) = self.comm_preset.clone() else {
            self.message_dialog("提示", "请先创建加载器配置模板", true, window, cx);
            return;
        };
        self.refresh_comm_current(cx);
        let cfg = self.comm_current.clone();
        let path = paths::template_file("", crate::core::config::TemplateKind::Communicator, &name);
        match crate::engine::persist::json_save(&path, &cfg) {
            Ok(()) => {
                self.comm = cfg;
                self.templates = TemplateStore::scan();
                self.last_template_snapshot = self.template_vm_snapshot();
                let presets: Vec<String> = self
                    .templates
                    .communicators
                    .iter()
                    .map(|t| t.name.clone())
                    .collect();
                set_select_items(&self.comm_vm.sel_preset, presets, Some(&name), window, cx);
                self.message_dialog("提示", "保存配置成功", true, window, cx);
            }
            Err(e) => self.message_dialog(
                "错误",
                format!("保存失败：{}", e.message()),
                true,
                window,
                cx,
            ),
        }
    }

    /// 新建 / 重命名预设：由命名对话框在确认后调用。
    pub fn create_comm_preset(&mut self, name: &str, window: &mut Window, cx: &mut App) {
        let cfg = CommunicatorConfig {
            communicator_type: CommunicatorType::OpenAi,
            server_url: "http://127.0.0.1:5000/v1".into(),
            ..Default::default()
        };
        let path = paths::template_file("", crate::core::config::TemplateKind::Communicator, name);
        match crate::engine::persist::json_save(&path, &cfg) {
            Ok(()) => {
                self.templates = TemplateStore::scan();
                self.last_template_snapshot = self.template_vm_snapshot();
                let presets: Vec<String> = self
                    .templates
                    .communicators
                    .iter()
                    .map(|t| t.name.clone())
                    .collect();
                set_select_items(&self.comm_vm.sel_preset, presets, Some(name), window, cx);
                self.comm = cfg.clone();
                self.comm_current = cfg.clone();
                self.comm_preset = Some(name.to_string());
                self.comm_vm.sync_form(&cfg, window, cx);
            }
            Err(e) => self.message_dialog(
                "错误",
                format!("创建失败：{}", e.message()),
                true,
                window,
                cx,
            ),
        }
    }

    pub fn rename_comm_preset(&mut self, from: &str, to: &str, window: &mut Window, cx: &mut App) {
        if from == to {
            return;
        }
        let kind = crate::core::config::TemplateKind::Communicator;
        let src = paths::template_file("", kind, from);
        let dst = paths::template_file("", kind, to);
        if dst.exists() {
            self.message_dialog("提示", "已存在同名的加载器配置", true, window, cx);
            return;
        }
        match std::fs::rename(&src, &dst) {
            Ok(()) => {
                let was_default = self.config.default_communicator.as_deref() == Some(from);
                if was_default {
                    self.config.default_communicator = Some(to.to_string());
                    let _ = crate::engine::persist::json_save(&paths::config_path(), &self.config);
                }
                self.comm_preset = Some(to.to_string());
                self.templates = TemplateStore::scan();
                self.last_template_snapshot = self.template_vm_snapshot();
                let presets: Vec<String> = self
                    .templates
                    .communicators
                    .iter()
                    .map(|t| t.name.clone())
                    .collect();
                set_select_items(&self.comm_vm.sel_preset, presets, Some(to), window, cx);
            }
            Err(e) => self.message_dialog("错误", format!("重命名失败：{e}"), true, window, cx),
        }
    }

    pub fn delete_comm_preset_now(&mut self, name: &str, window: &mut Window, cx: &mut App) {
        let path = paths::template_file("", crate::core::config::TemplateKind::Communicator, name);
        match std::fs::remove_file(&path) {
            Ok(()) => {
                if self.config.default_communicator.as_deref() == Some(name) {
                    self.config.default_communicator = None;
                    let _ = crate::engine::persist::json_save(&paths::config_path(), &self.config);
                }
                self.templates = TemplateStore::scan();
                self.last_template_snapshot = self.template_vm_snapshot();
                let presets: Vec<String> = self
                    .templates
                    .communicators
                    .iter()
                    .map(|t| t.name.clone())
                    .collect();
                let next = presets.first().cloned();
                set_select_items(
                    &self.comm_vm.sel_preset,
                    presets,
                    next.as_deref(),
                    window,
                    cx,
                );
                if let Some(next) = next {
                    self.select_comm_preset(&next, window, cx);
                } else {
                    self.comm_preset = None;
                }
            }
            Err(e) => self.message_dialog("错误", format!("删除失败：{e}"), true, window, cx),
        }
    }

    pub fn set_default_comm_preset(&mut self, window: &mut Window, cx: &mut App) {
        let Some(name) = self.comm_preset.clone() else {
            self.message_dialog("提示", "请先选择加载器配置模板", true, window, cx);
            return;
        };
        self.refresh_comm_current(cx);
        let old = load_comm_config(&self.templates, Some(&name));
        let same = old
            .as_ref()
            .map(|c| c.is_same(&self.comm_current))
            .unwrap_or(false);
        if !same {
            self.message_dialog(
                "提示",
                "检测到当前加载器配置模板被修改，请先保存",
                true,
                window,
                cx,
            );
            return;
        }
        self.config.default_communicator = Some(name.clone());
        match crate::engine::persist::json_save(&paths::config_path(), &self.config) {
            Ok(()) => {
                self.message_dialog(
                    "提示",
                    format!("设置[{name}]为默认加载器模板成功"),
                    true,
                    window,
                    cx,
                );
            }
            Err(e) => self.message_dialog(
                "错误",
                format!("保存失败：{}", e.message()),
                true,
                window,
                cx,
            ),
        }
    }

    pub fn model_bar_text(&self) -> String {
        match self.comm_current.communicator_type {
            CommunicatorType::OpenAi => "正在使用OpenAI模型通讯器".into(),
            CommunicatorType::Llama => {
                if self.comm_loading {
                    format!("加载模型中… {:.2}%", self.comm_progress)
                } else if self.comm_loaded {
                    let name = std::path::Path::new(&self.comm_current.model_path)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_string();
                    format!("已加载模型 [{name}]")
                } else {
                    "未加载模型".into()
                }
            }
        }
    }

    pub fn manual_enabled(&self) -> bool {
        !self.has_running_task()
            && !self.manual.busy
            && (self.comm_current.communicator_type != CommunicatorType::Llama || self.comm_loaded)
    }

    pub fn trigger_manual_translate(&mut self, window: &mut Window, cx: &mut App) {
        if !self.manual_enabled() || self.manual.busy {
            return;
        }
        let input = self.manual.input.read(cx).value().to_string();
        if input.trim().is_empty() {
            return;
        }
        self.refresh_comm_current(cx);
        let cfg = self.comm_current.clone();
        let params = self.manual.read_params(cx);
        let system_prompt = self.manual.system_prompt.read(cx).value().to_string();
        let user_prompt = self.manual.prompt.read(cx).value().to_string();
        self.manual.busy = true;
        self.manual.error = None;
        self.log(format!("手动翻译：{}", short_preview(&input)));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<(String, f64), String> {
                let comm = build_communicator(&cfg).map_err(|e| e.message())?;
                let headers = [ExampleDialogue::new("system", system_prompt)];
                let text = format!("{user_prompt}{input}");
                comm.translate(&params, &headers, &[], &text, &|| false)
                    .map_err(|e| e.message())
            })();
            if let Ok(sender) = tx.lock() {
                let _ = sender.send(BgMsg::Manual(result));
            }
        });
        let _ = window;
    }

    pub fn on_drop_files(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut App) {
        self.drop_paths(paths, window, cx);
    }

    pub fn set_drag_hover(&mut self, hover: bool, cx: &mut Context<Self>) {
        if self.drag_hover != hover {
            self.drag_hover = hover;
            cx.notify();
        }
    }
}

// ───────────────────────────── 辅助函数 ─────────────────────────────

pub fn load_comm_config(store: &TemplateStore, name: Option<&str>) -> Option<CommunicatorConfig> {
    let item = match name {
        Some(n) => store.communicators.iter().find(|t| t.name == n),
        None => store.communicators.first(),
    }?;
    templates::load_communicator_item(item).ok()
}

fn tpl_params(d: &TemplateConfigData, gi: usize) -> &TranslateParams {
    match gi {
        0 => &d.params_first_mult,
        1 => &d.params_first_single,
        _ => &d.params_retry,
    }
}

fn tpl_params_mut(d: &mut TemplateConfigData, gi: usize) -> &mut TranslateParams {
    match gi {
        0 => &mut d.params_first_mult,
        1 => &mut d.params_first_single,
        _ => &mut d.params_retry,
    }
}

pub fn now_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn short_preview(s: &str) -> String {
    let first = s
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let mut out: String = first.chars().take(24).collect();
    if first.chars().count() > 24 {
        out.push('…');
    }
    out
}

impl Focusable for AppRoot {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for AppRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::shell::render_shell(self, window, cx)
    }
}
// ───────────────────────────── 视图辅助命令 ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsFlag {
    Retry,
    AutoShutdown,
}

impl AppRoot {
    /// 卡片上的开始 / 暂停切换。
    pub fn toggle_task_play(&mut self, dic: &str, window: &mut Window, cx: &mut App) {
        let Some(task) = self.store.find(dic).cloned() else {
            return;
        };
        match task.state {
            TaskState::WaitTranslate
            | TaskState::Translating
            | TaskState::WaitPause
            | TaskState::Cleaning => {
                self.pause_task(dic, cx);
            }
            _ => self.start_task(dic, window, cx),
        }
    }

    /// 设置视图草稿中的勾选项变更。
    pub fn set_settings_flag(&mut self, flag: SettingsFlag, checked: bool) {
        let Some(d) = &mut self.settings_draft else {
            return;
        };
        match flag {
            SettingsFlag::Retry => d.translate_failed_again = checked,
            SettingsFlag::AutoShutdown => d.auto_shutdown = checked,
        }
    }
}

impl AppRoot {
    // ───────────────────────────── 模型面板辅助 ─────────────────────────────

    pub fn pick_model_file(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(path) = crate::ui::file_dialog::pick_model_file() {
            self.comm.model_path = path.to_string_lossy().into_owned();
            self.refresh_comm_current(cx);
            self.log(format!("已选择模型文件：{}", self.comm.model_path));
        }
        let _ = window;
    }

    pub fn set_disable_thinking(&mut self, checked: bool, cx: &mut App) {
        if self.comm.disable_thinking == checked {
            return;
        }
        self.comm.disable_thinking = checked;
        self.refresh_comm_current(cx);
        self.log(if checked {
            "已开启自动关闭大模型思考模式"
        } else {
            "已关闭自动关闭大模型思考模式"
        });
    }

    pub fn toggle_load_model(&mut self, window: &mut Window, cx: &mut App) {
        if self.comm_loading {
            self.comm_loading = false;
            self.comm_progress = 0.0;
            self.log("已取消加载模型");
            return;
        }
        if self.comm_loaded {
            self.comm_loaded = false;
            self.comm_progress = 0.0;
            self.log("已卸载模型");
            return;
        }
        if self.comm.model_path.trim().is_empty()
            || !std::path::Path::new(&self.comm.model_path).is_file()
        {
            self.message_dialog("提示", "请先选择模型文件", true, window, cx);
            return;
        }
        // 本地 GGUF 推理运行库尚未接入，这里如实告知，不假装加载成功。
        self.message_dialog(
            "提示",
            "当前版本尚未接入本地模型推理运行库，无法加载模型",
            true,
            window,
            cx,
        );
    }

    pub fn toggle_auto_load(&mut self, checked: bool, cx: &mut App) {
        self.comm.auto_load_model = checked;
        self.refresh_comm_current(cx);
    }

    pub fn open_instruct_file(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(name) = self
            .comm_vm
            .sel_instruct
            .read(cx)
            .selected_value()
            .map(|s| s.to_string())
        {
            if let Some(path) = self.templates.find_file(TemplateKind::Instruct, &name) {
                if let Err(e) = crate::engine::fs_util::open_file(&path) {
                    self.log(format!("打开对话格式文件失败：{}", e.message()));
                }
                return;
            }
        }
        let _ = window;
        self.log("未选择对话格式");
    }

    pub fn open_instruct_folder(&mut self) {
        if let Err(e) = crate::engine::fs_util::open_in_file_manager(&paths::instruct_root()) {
            self.log(format!("打开文件夹失败：{}", e.message()));
        }
    }

    // ───────────────────────────── 规则模板辅助 ─────────────────────────────

    pub fn selected_rule_path(&self, kind: TemplateKind, cx: &App) -> Option<PathBuf> {
        let sel = match kind {
            TemplateKind::Prompt => &self.template_vm.sel_prompt,
            TemplateKind::Replace => &self.template_vm.sel_replace,
            TemplateKind::Clean => &self.template_vm.sel_clean,
            TemplateKind::Verification => &self.template_vm.sel_verify,
            _ => return None,
        };
        let name = sel.read(cx).selected_value()?.to_string();
        let dic_name = self.template_draft.as_ref()?.template_dic.clone()?;
        let dic = self.templates.dic(&dic_name)?;
        let item = match kind {
            TemplateKind::Prompt => dic.prompt.iter().find(|t| t.name == name),
            TemplateKind::Replace => dic.replace.iter().find(|t| t.name == name),
            TemplateKind::Clean => dic.clean.iter().find(|t| t.name == name),
            TemplateKind::Verification => dic.verification.iter().find(|t| t.name == name),
            _ => None,
        }?;
        Some(item.path.clone())
    }

    pub fn open_rule_file(&mut self, kind: TemplateKind, window: &mut Window, cx: &mut App) {
        match self.selected_rule_path(kind, cx) {
            Some(path) => {
                if let Err(e) = crate::engine::fs_util::open_file(&path) {
                    self.log(format!("打开文件失败：{}", e.message()));
                }
            }
            None => self.log("请先选择要打开的规则文件"),
        }
        let _ = window;
    }

    pub fn open_rule_folder(&mut self, kind: TemplateKind, window: &mut Window, cx: &mut App) {
        let dir = self
            .selected_rule_path(kind, cx)
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .or_else(|| {
                self.template_draft
                    .as_ref()
                    .and_then(|d| d.template_dic.clone())
                    .and_then(|n| self.templates.dic(&n).map(|d| d.dir.clone()))
            });
        match dir {
            Some(dir) => {
                if let Err(e) = crate::engine::fs_util::open_in_file_manager(&dir) {
                    self.log(format!("打开文件夹失败：{}", e.message()));
                }
            }
            None => self.log("请先选择模板目录"),
        }
        let _ = window;
    }
}

impl AppRoot {
    /// 当前选中的清理规则（用于测试弹窗）。
    pub fn selected_clean_rule(&self, cx: &App) -> Result<crate::engine::rules::CleanRule, String> {
        let path = self
            .selected_rule_path(TemplateKind::Clean, cx)
            .ok_or_else(|| "请先选择清理校验规则".to_string())?;
        let dic = self
            .template_draft
            .as_ref()
            .and_then(|d| d.template_dic.clone())
            .unwrap_or_default();
        crate::engine::rules::load_clean_rule(&path, &dic)
    }

    pub fn selected_verify_rule(
        &self,
        cx: &App,
    ) -> Result<crate::engine::rules::VerifyRule, String> {
        let path = self
            .selected_rule_path(TemplateKind::Verification, cx)
            .ok_or_else(|| "请先选择结果校验规则".to_string())?;
        crate::engine::rules::load_verify_rule(&path)
    }

    /// 查看当前对话格式脚本内容。
    pub fn view_instruct_template(&mut self, window: &mut Window, cx: &mut App) {
        let name = self
            .comm_vm
            .sel_instruct
            .read(cx)
            .selected_value()
            .map(|s| s.to_string());
        let Some(name) = name else {
            self.message_dialog("提示", "未选择对话格式", true, window, cx);
            return;
        };
        match self.templates.find_file(TemplateKind::Instruct, &name) {
            Some(path) => match std::fs::read_to_string(&path) {
                Ok(text) => self.message_dialog("提示", text, true, window, cx),
                Err(e) => {
                    self.message_dialog("错误", format!("读取文件失败：{e}"), true, window, cx)
                }
            },
            None => self.message_dialog("提示", "对话格式文件不存在", true, window, cx),
        }
    }

    pub fn quit_app(&mut self, window: &mut Window, cx: &mut App) {
        self.tray = None;
        window.remove_window();
        cx.quit();
    }

    pub fn hide_to_tray(&mut self, window: &mut Window, cx: &mut App) {
        crate::platform::hide_window(window);
        if self.tray.is_some() {
            self.log("已隐藏至系统托盘图标");
        }
        let _ = cx;
    }
}

impl AppRoot {
    /// 打开当前模板配置所在的目录。
    pub fn open_active_template_folder(&mut self, window: &mut Window, cx: &mut App) {
        let dir = paths::templates_root();
        if let Err(e) = fs_util::open_in_file_manager(&dir) {
            self.log(format!("打开文件夹失败：{}", e.message()));
        }
        let _ = (window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(stamp: &str, msg: &str) -> LogLine {
        LogLine {
            stamp: stamp.to_string(),
            msg: msg.to_string(),
        }
    }

    #[test]
    fn logs_to_text_joins_with_newlines() {
        let mut logs = VecDeque::new();
        assert_eq!(logs_to_text(&logs), "");
        logs.push_back(line("2026-12-29 17:00:00", "程序启动"));
        logs.push_back(line("2026-12-29 17:00:01", "开始翻译\n第二行"));
        assert_eq!(
            logs_to_text(&logs),
            "[2026-12-29 17:00:00]程序启动\n[2026-12-29 17:00:01]开始翻译\n第二行"
        );
    }
}
