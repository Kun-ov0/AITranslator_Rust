//! 翻译执行器：`TranslatorBase` + KV / Tpp / Srt / Txt 四个翻译器的逐条移植。
//!
//! 运行在独立线程中，通过 `EngineEvent` 回调把日志、状态、进度、速度送回 UI 线程。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use crate::core::config::{
    CommunicatorConfig, ConfigSaveSet, ExampleDialogue, TaskState, TemplateConfigData,
    TranslateDataType, TranslateParams,
};
use crate::core::error::AppError;
use crate::core::task::Task;
use crate::core::templates::{self, TemplateStore};
use crate::engine::communicator::{self, Communicator, TranslateError};
use crate::engine::line_break::{DEFAULT_ESCAPES, calculate_newline_positions, insert_newlines};
use crate::engine::persist::SrtData as SrtItem;
use crate::engine::rules::{VerifyRule, load_clean_rule, load_verify_rule};
use crate::engine::speed::SpeedMeter;
use crate::engine::translate_data::AnyData;

// ───────────────────────────── 事件与结果 ─────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// 全部成功并已合并，输出文件已生成。
    Completed,
    /// 存在翻译失败项且不再重翻，等待手动处理 / 确认合并。
    NeedMerge,
    /// 暂停或出错停止；`user_cancelled` 为 true 表示是用户主动暂停。
    Paused {
        message: String,
        user_cancelled: bool,
    },
    /// 启动前校验失败（模板配置缺失等），任务状态由 UI 还原。
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum EngineEvent {
    Log(String),
    State(TaskState),
    Progress(f64),
    Speed(f64),
    Done(Outcome),
}

#[derive(Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// 当前本地时间，格式对齐 C# `DateTime.Now:G`（如 `2026/12/28 14:05:33`）。
pub fn now_stamp() -> String {
    use chrono::{Datelike, Timelike};
    let now = chrono::Local::now();
    format!(
        "{}/{}/{} {}:{:02}:{:02}",
        now.year(),
        now.month(),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

// ───────────────────────────── 运行配置 ─────────────────────────────

#[derive(Clone, Debug)]
pub struct RunConfig {
    pub dic_name: String,
    pub file_name: String,
    pub kind: TranslateDataType,
    pub template_name: String,
    pub template: TemplateConfigData,
    pub template_dic_name: String,
    pub template_dic_dir: std::path::PathBuf,
    pub replaces: Vec<(String, String)>,
    pub communicator: CommunicatorConfig,
    pub set: ConfigSaveSet,
}

impl RunConfig {
    /// 在 UI 线程调用：完成旧版 `CreateTranslator` 的同步校验并解析模板路径。
    pub fn from_task(
        task: &Task,
        set: &ConfigSaveSet,
        communicator: &CommunicatorConfig,
    ) -> Result<Self, AppError> {
        if !task.dir().is_dir() {
            return Err(AppError::known(format!(
                "任务[{}]文件夹已被删除，无法打开文件夹，此任务将被删除",
                task.file_name
            )));
        }
        let template_name = task
            .template_config
            .clone()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::known("请先配置翻译模板"))?;
        let template = templates::load_template_config(&template_name)?;
        let dic_name = template
            .template_dic
            .clone()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::known("请先配置模板文件夹"))?;
        let store = TemplateStore::scan();
        let dic_dir = store.dic(&dic_name).map(|d| d.dir.clone()).ok_or_else(|| {
            AppError::known(format!(
                "模板文件夹{dic_name}不存在，请确认模板文件夹是否已被删除"
            ))
        })?;
        Ok(Self {
            dic_name: task.dic_name.clone(),
            file_name: task.file_name.clone(),
            kind: task.kind,
            template_name,
            template,
            template_dic_name: dic_name,
            template_dic_dir: dic_dir,
            replaces: task.replaces.clone(),
            communicator: communicator.clone(),
            set: set.clone(),
        })
    }

    fn template_file(
        &self,
        kind: crate::core::config::TemplateKind,
        name: &str,
        label: &str,
    ) -> Result<std::path::PathBuf, String> {
        let path = paths_for(&self.template_dic_dir, kind, name);
        if !path.is_file() {
            return Err(format!("{label}[{name}]不存在，请确认文件是否已被删除"));
        }
        Ok(path)
    }
}

fn paths_for(
    dic_dir: &std::path::Path,
    kind: crate::core::config::TemplateKind,
    name: &str,
) -> std::path::PathBuf {
    use crate::core::config::TemplateKind as K;
    use crate::core::paths as p;
    match kind {
        K::Prompt => dic_dir.join(p::PROMPT_DIR).join(format!("{name}.json")),
        K::Replace => dic_dir.join(p::REPLACE_DIR).join(format!("{name}.json")),
        K::Clean => dic_dir.join(p::CLEAN_DIR).join(format!("{name}.csx")),
        K::Verification => dic_dir.join(p::VERIFY_DIR).join(format!("{name}.csx")),
        K::Instruct => p::instruct_root().join(format!("{name}.csx")),
        K::Communicator => p::communicators_root().join(format!("{name}.json")),
    }
}

// ───────────────────────────── 执行环境 ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TryKind {
    Mult,
    Single,
    Retry,
}

type EmitFn<'a> = &'a (dyn Fn(EngineEvent) + Send + Sync);

#[derive(Clone)]
struct Env<'a> {
    cfg: &'a RunConfig,
    comm: Arc<dyn Communicator>,
    emit: EmitFn<'a>,
    cancel: CancelFlag,
    example: Vec<ExampleDialogue>,
    verify: VerifyRule,
    history: VecDeque<ExampleDialogue>,
    /// 翻译速度：最近 3 秒窗口内完成的条目数 / 秒（仅主线程的 Env 会更新）。
    speed: SpeedMeter,
}

impl<'a> Env<'a> {
    fn emit(&self, ev: EngineEvent) {
        (self.emit)(ev);
    }
    fn log_ts(&self, msg: impl AsRef<str>) {
        (self.emit)(EngineEvent::Log(format!(
            "[{}]{}",
            now_stamp(),
            msg.as_ref()
        )));
    }
    fn log_pair(&self, source: &str, translated: &str) {
        (self.emit)(EngineEvent::Log(format!(
            "\r\n{source}\r\n    ⬇\r\n{translated}"
        )));
    }
    fn emit_state(&self, state: TaskState) {
        self.emit(EngineEvent::State(state));
    }
    fn record_speed(&mut self, entries: usize) {
        if entries == 0 {
            return;
        }
        let rate = self.speed.record(entries);
        self.emit(EngineEvent::Speed(rate));
    }
    fn tick_speed(&mut self) {
        let rate = self.speed.tick();
        self.emit(EngineEvent::Speed(rate));
    }
    fn cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    fn add_history(&mut self, source: &str, translated: &str) {
        let max = self.cfg.template.history_count.max(0) as usize;
        if max == 0 {
            return;
        }
        while self.history.len() >= max * 2 {
            self.history.pop_front();
            self.history.pop_front();
        }
        self.history.push_back(ExampleDialogue::new(
            "user",
            format!("这里是你需要翻译的文本：{source}"),
        ));
        self.history
            .push_back(ExampleDialogue::new("assistant", translated));
    }

    fn params(&self, kind: TryKind) -> &TranslateParams {
        match kind {
            TryKind::Mult => &self.cfg.template.params_first_mult,
            TryKind::Single => &self.cfg.template.params_first_single,
            TryKind::Retry => &self.cfg.template.params_retry,
        }
    }

    /// 对应 `TryTranslate`：headers = 示例除最后一条；history 可选；输入 = 最后一条示例内容 + 文本。
    fn try_translate(
        &mut self,
        text: &str,
        prompt_with_text: &str,
        use_history: bool,
        kind: TryKind,
    ) -> Result<String, TranslateError> {
        if self.example.is_empty() {
            return Err(TranslateError::Known(
                "提示词模板为空，请先配置提示词模板".into(),
            ));
        }
        let headers = &self.example[..self.example.len() - 1];
        let histories: Vec<ExampleDialogue> = if use_history {
            self.history.iter().cloned().collect()
        } else {
            Vec::new()
        };
        let input = format!("{prompt_with_text}{text}");
        let params = self.params(kind).clone();
        let cancelled = self.cancel.clone();
        let result = self
            .comm
            .translate(&params, headers, &histories, &input, &move || {
                cancelled.is_cancelled()
            })?;
        Ok(result.0)
    }

    fn last_prompt(&self) -> String {
        self.example
            .last()
            .map(|m| m.content.clone())
            .unwrap_or_default()
    }

    /// 单句翻译：去转义符 → 翻译 → 按原相对位置回插换行。
    fn translate_single(
        &mut self,
        value: &str,
        use_history: bool,
        retry: bool,
    ) -> Result<String, TranslateError> {
        let (positions, processed) = calculate_newline_positions(value, &DEFAULT_ESCAPES);
        let prompt = self.last_prompt();
        let kind = if retry {
            TryKind::Retry
        } else {
            TryKind::Single
        };
        let result = self.try_translate(&processed, &prompt, use_history, kind)?;
        Ok(insert_newlines(&result, &positions))
    }

    /// 批量合并翻译：按 `\n` 拼接，返回结果行数不一致时返回 `None` 由调用方逐条翻译。
    fn translate_mult(
        &mut self,
        values: &[String],
        use_history: bool,
    ) -> Result<Option<Vec<String>>, TranslateError> {
        let mut positions_list = Vec::with_capacity(values.len());
        let mut processed_texts = Vec::with_capacity(values.len());
        for v in values {
            let (pos, processed) = calculate_newline_positions(v, &DEFAULT_ESCAPES);
            positions_list.push(pos);
            processed_texts.push(processed);
        }
        let joined = processed_texts.join("\n");
        let prompt = format!("{}\n", self.last_prompt());
        let result = self.try_translate(&joined, &prompt, use_history, TryKind::Mult)?;
        let parts: Vec<&str> = result.split('\n').collect();
        if parts.len() != values.len() {
            return Ok(None);
        }
        Ok(Some(
            parts
                .iter()
                .enumerate()
                .map(|(i, p)| insert_newlines(p, &positions_list[i]))
                .collect(),
        ))
    }

    /// 不处理换行符的翻译（Txt / Srt 使用）。
    fn translate_no_reset(
        &mut self,
        value: &str,
        use_history: bool,
        kind: TryKind,
    ) -> Result<String, TranslateError> {
        let prompt = self.last_prompt();
        self.try_translate(value, &prompt, use_history, kind)
    }
}

// ───────────────────────────── 入口 ─────────────────────────────

/// 在后台线程启动翻译任务；所有状态变化通过 `emit` 回传，最终必然发出 `EngineEvent::Done`。
pub fn spawn(
    cfg: RunConfig,
    cancel: CancelFlag,
    emit: impl Fn(EngineEvent) + Send + Sync + 'static,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name(format!("translate-{}", cfg.dic_name))
        .spawn(move || {
            let outcome = run(cfg, cancel.clone(), &emit);
            emit(EngineEvent::Done(outcome));
        })
        .expect("无法创建翻译线程")
}

fn run(cfg: RunConfig, cancel: CancelFlag, emit: EmitFn<'_>) -> Outcome {
    // 1. 读取提示词 / 校验规则 / 替换词 / 翻译数据（旧版 TranslatorBase 构造函数的校验）
    let prompt_name = match cfg
        .template
        .prompt_template
        .clone()
        .filter(|s| !s.is_empty())
    {
        Some(n) => n,
        None => return paused(emit, "请先配置提示词模板", false),
    };
    let prompt_path = match cfg.template_file(
        crate::core::config::TemplateKind::Prompt,
        &prompt_name,
        "提示词模板",
    ) {
        Ok(p) => p,
        Err(msg) => return paused(emit, &msg, false),
    };
    let example = match templates::load_prompt(&prompt_path) {
        Ok(e) => e,
        Err(e) => return paused(emit, &e.message(), false),
    };

    let verify_name = match cfg
        .template
        .verification_template
        .clone()
        .filter(|s| !s.is_empty())
    {
        Some(n) => n,
        None => return paused(emit, "请先配置校验规则模板", false),
    };
    let verify_path = match cfg.template_file(
        crate::core::config::TemplateKind::Verification,
        &verify_name,
        "校验规则模板",
    ) {
        Ok(p) => p,
        Err(msg) => return paused(emit, &msg, false),
    };
    let verify = match load_verify_rule(&verify_path) {
        Ok(v) => v,
        Err(msg) => return paused(emit, &msg, false),
    };

    let mut data = match AnyData::load(cfg.kind, &cfg.dic_name) {
        Ok(d) => d,
        Err(e) => return paused(emit, &e.message(), false),
    };

    let replace_name = match cfg
        .template
        .replace_template
        .clone()
        .filter(|s| !s.is_empty())
    {
        Some(n) => n,
        None => return paused(emit, "请先配置替换词模板", false),
    };
    let replace_path = match cfg.template_file(
        crate::core::config::TemplateKind::Replace,
        &replace_name,
        "替换词模板",
    ) {
        Ok(p) => p,
        Err(msg) => return paused(emit, &msg, false),
    };
    let mut replaces: Vec<(String, String)> = match templates::load_replace(&replace_path) {
        Ok(r) => r,
        Err(e) => return paused(emit, &e.message(), false),
    };
    for (k, v) in &cfg.replaces {
        if let Some(pos) = replaces.iter().position(|(rk, _)| rk == k) {
            replaces[pos].1 = v.clone();
        } else {
            replaces.push((k.clone(), v.clone()));
        }
    }

    // 初始进度
    emit(EngineEvent::Progress(data.progress()));

    // 2. 清理阶段
    if !data.is_cleaned() {
        emit(EngineEvent::State(TaskState::Cleaning));
        emit(EngineEvent::Log(format!("[{}]开始清理", now_stamp())));
        let clean_name = match cfg
            .template
            .clean_template
            .clone()
            .filter(|s| !s.is_empty())
        {
            Some(n) => n,
            None => return paused(emit, "请先配置好清理规则模板", false),
        };
        let clean_path = match cfg.template_file(
            crate::core::config::TemplateKind::Clean,
            &clean_name,
            "清理模板文件",
        ) {
            Ok(p) => p,
            Err(msg) => return paused(emit, &msg, false),
        };
        let rule = match load_clean_rule(&clean_path, &cfg.template_dic_name) {
            Ok(r) => r,
            Err(msg) => return paused(emit, &msg, false),
        };
        let cancelled = cancel.clone();
        let cleaned = data.clear(&rule, &move || cancelled.is_cancelled());
        if let Err(err) = cleaned {
            if cancel.is_cancelled() {
                return user_paused(emit);
            }
            return paused(emit, &err.message(), false);
        }
        emit(EngineEvent::Progress(data.progress()));
    }

    // 3. 翻译阶段
    if cancel.is_cancelled() {
        return user_paused(emit);
    }
    emit(EngineEvent::State(TaskState::Translating));
    emit(EngineEvent::Log(format!("[{}]开始翻译", now_stamp())));
    let comm = match communicator::build_communicator(&cfg.communicator) {
        Ok(c) => c,
        Err(e) => return paused(emit, &e.message(), false),
    };
    data.get_untranslated();

    let mut history = VecDeque::new();
    let history_count = cfg.template.history_count.max(0) as usize;
    if history_count > 0 {
        for (src, dst) in data.history(history_count) {
            let max = history_count * 2;
            while history.len() >= max {
                history.pop_front();
            }
            history.push_back(ExampleDialogue::new(
                "user",
                format!("这里是你需要翻译的文本：{src}"),
            ));
            if history.len() >= max {
                history.pop_front();
            }
            history.push_back(ExampleDialogue::new("assistant", dst));
        }
    }

    let mut env = Env {
        cfg: &cfg,
        comm,
        emit,
        cancel: cancel.clone(),
        example,
        verify,
        history,
        speed: SpeedMeter::new(),
    };

    // 并发线程数：默认取自设置；DeepSeek / TokenHub 参考项目做法限制在 4 线程以内，
    // 避免过高并发同时制造大量冷前缀请求、削弱 Prompt Cache 命中率。
    let requested_workers = cfg.set.worker_count();
    let mut workers = requested_workers;
    let model_l = cfg.communicator.model.to_lowercase();
    let base_l = cfg.communicator.server_url.to_lowercase();
    let prompt_cache_vendor = model_l.contains("deepseek")
        || base_l.contains("deepseek")
        || base_l.contains("tokenhub.tencentmaas.com");
    if prompt_cache_vendor && workers > 4 {
        workers = 4;
        env.log_ts(format!(
            "Prompt缓存优化：并发 {requested_workers} → {workers}，减少冷前缀同时构建"
        ));
    }
    env.log_ts(format!("并发翻译：{workers} 线程"));

    if let Err(e) = translate_pass(&mut env, &mut data, &replaces, workers) {
        return match e {
            TranslateError::Cancelled => user_paused(emit),
            TranslateError::Known(msg) => paused(emit, &msg, false),
        };
    }
    if let Err(msg) = save_files(&env, &data) {
        return paused(emit, &msg, false);
    }

    // 4. 失败重翻 / 合并
    let retry_times = if cfg.set.translate_failed_again {
        cfg.set.retry_times() as usize
    } else {
        0
    };
    let mut i = 0usize;
    loop {
        if data.failed_count() == 0 {
            env.log_ts("开始合并翻译文件");
            env.emit_state(TaskState::Merging);
            if let Err(e) = data.merge(&cfg.file_name) {
                return paused(emit, &e.message(), false);
            }
            env.log_ts("翻译完成");
            return Outcome::Completed;
        }
        if i >= retry_times {
            env.log_ts("翻译完成，但存在翻译失败的文件，请手动翻译后合并");
            return Outcome::NeedMerge;
        }
        let retry_workers = workers.min(2);
        env.log_ts(format!(
            "开始第{}次重翻失败部分（低并发 {retry_workers} 线程）",
            i + 1
        ));
        data.clear_failed();
        data.get_untranslated();
        if let Err(e) = translate_pass(&mut env, &mut data, &replaces, retry_workers) {
            return match e {
                TranslateError::Cancelled => user_paused(emit),
                TranslateError::Known(msg) => paused(emit, &msg, false),
            };
        }
        if let Err(msg) = save_files(&env, &data) {
            return paused(emit, &msg, false);
        }
        i += 1;
    }
}

fn paused(emit: EmitFn<'_>, message: &str, user_cancelled: bool) -> Outcome {
    emit(EngineEvent::Log(format!(
        "[{}]{} 翻译暂停",
        now_stamp(),
        message
    )));
    Outcome::Paused {
        message: message.to_string(),
        user_cancelled,
    }
}

fn user_paused(emit: EmitFn<'_>) -> Outcome {
    paused(emit, "按下暂停按钮", true)
}

fn save_files(env: &Env, data: &AnyData) -> Result<(), String> {
    if let Err(e) = data.save_successful() {
        return Err(e.message());
    }
    if let Err(e) = data.save_failed() {
        return Err(e.message());
    }
    let _ = env;
    Ok(())
}

fn save_with_retry(
    env: &Env,
    label: &str,
    f: impl Fn() -> Result<(), AppError>,
) -> Result<(), TranslateError> {
    let mut count = 0;
    loop {
        match f() {
            Ok(()) => return Ok(()),
            Err(e) => {
                count += 1;
                if count >= 3 {
                    return Err(TranslateError::Known(e.message()));
                }
                env.log_ts(format!("记录[{label}]失败,将进行第{}次尝试", count + 1));
                std::thread::sleep(std::time::Duration::from_millis(500));
                if env.cancelled() {
                    return Err(TranslateError::Cancelled);
                }
            }
        }
    }
}

fn calculate_progress(env: &Env, data: &AnyData) {
    env.emit(EngineEvent::Progress(data.progress()));
}

// ───────────────────────────── 并发调度 ─────────────────────────────

/// 并发池向调用线程回调的事件。
enum PoolEvent<R> {
    /// 某个任务完成，`R` 为该任务产出的结果。
    Result(usize, R),
    /// 定时心跳：没有新任务完成时也刷新一次速度（供最近 3 秒滚动窗口回落）。
    Tick,
}

/// 用 `workers` 个线程并发处理任务；结果通过 channel 回到调用线程，
/// 由 `on_event` 在调用线程里串行写入翻译数据并保存，避免多线程同时改文件。
fn run_parallel<'a, T, R, W, C>(
    tasks: Vec<T>,
    workers: usize,
    cancel: &CancelFlag,
    base_env: &Env<'a>,
    work: W,
    mut on_event: C,
) -> Result<(), TranslateError>
where
    T: Send + Sync,
    R: Send,
    W: Fn(usize, &T, &mut Env<'a>) -> Result<R, TranslateError> + Sync,
    C: FnMut(PoolEvent<R>) -> Result<(), TranslateError>,
{
    if tasks.is_empty() {
        return Ok(());
    }

    let n_workers = workers.max(1).min(tasks.len());
    let (tx, rx) = mpsc::channel::<(usize, Result<R, TranslateError>)>();
    let next = AtomicUsize::new(0);
    let abort = AtomicBool::new(false);
    let mut first_err: Option<TranslateError> = None;

    std::thread::scope(|scope| {
        for _ in 0..n_workers {
            let tx = tx.clone();
            let tasks_ref = &tasks;
            let work_ref = &work;
            let next_ref = &next;
            let abort_ref = &abort;
            scope.spawn(move || {
                let mut local = base_env.clone();
                loop {
                    if cancel.is_cancelled() || abort_ref.load(Ordering::SeqCst) {
                        break;
                    }
                    let idx = next_ref.fetch_add(1, Ordering::SeqCst);
                    if idx >= tasks_ref.len() {
                        break;
                    }
                    let result = work_ref(idx, &tasks_ref[idx], &mut local);
                    let cancelled = matches!(result, Err(TranslateError::Cancelled));
                    if tx.send((idx, result)).is_err() {
                        break;
                    }
                    if cancelled {
                        break;
                    }
                }
            });
        }
        drop(tx);
        loop {
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok((idx, result)) => {
                    if first_err.is_some() {
                        continue;
                    }
                    match result {
                        Ok(value) => {
                            if let Err(e) = on_event(PoolEvent::Result(idx, value)) {
                                first_err = Some(e);
                                abort.store(true, Ordering::SeqCst);
                            }
                        }
                        Err(e) => {
                            first_err = Some(e);
                            abort.store(true, Ordering::SeqCst);
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if first_err.is_none() && !cancel.is_cancelled() {
                        if let Err(e) = on_event(PoolEvent::Tick) {
                            first_err = Some(e);
                            abort.store(true, Ordering::SeqCst);
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    if let Some(e) = first_err {
        Err(e)
    } else if cancel.is_cancelled() {
        Err(TranslateError::Cancelled)
    } else {
        Ok(())
    }
}

// ───────────────────────────── 四个翻译器 ─────────────────────────────

#[derive(Clone)]
struct BatchTask<K> {
    keys: Vec<K>,
    values: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StoreKind {
    Kv,
    Tpp,
}

fn build_batch_tasks<K: Clone>(
    items: &[(K, String)],
    replaces: &[(String, String)],
    max_len: usize,
    inclusive: bool,
) -> Vec<BatchTask<K>> {
    let mut tasks = Vec::new();
    let mut keys: Vec<K> = Vec::new();
    let mut values: Vec<String> = Vec::new();
    let mut length = 0usize;

    for (idx, (key, raw_value)) in items.iter().enumerate() {
        let value = apply_replaces(raw_value, replaces);
        keys.push(key.clone());
        length += value.encode_utf16().count();
        values.push(value);
        let hit = if inclusive {
            length >= max_len
        } else {
            length > max_len
        };
        if hit || idx + 1 == items.len() {
            tasks.push(BatchTask {
                keys: std::mem::take(&mut keys),
                values: std::mem::take(&mut values),
            });
            length = 0;
        }
    }
    tasks
}

fn translate_pass(
    env: &mut Env,
    data: &mut AnyData,
    replaces: &[(String, String)],
    workers: usize,
) -> Result<(), TranslateError> {
    match data {
        AnyData::Kv(_) => kv_or_tpp_pass(env, data, replaces, StoreKind::Kv, workers),
        AnyData::Tpp(_) => kv_or_tpp_pass(env, data, replaces, StoreKind::Tpp, workers),
        AnyData::Srt(_) => srt_pass(env, data, replaces, workers),
        AnyData::Txt(_) => txt_pass(env, data, replaces, workers),
    }
}

fn apply_replaces(text: &str, replaces: &[(String, String)]) -> String {
    let mut value = text.to_string();
    for (k, v) in replaces {
        if !k.is_empty() {
            value = value.replace(k, v);
        }
    }
    value
}

/// 校验结果：通过（可能经过一次重译）或最终失败（保留最后一次译文）。
enum Verified {
    Ok(String),
    Failed(String),
}

/// 校验 + 失败时用 Retry 参数重译一次（KV / Tpp 共用）。
/// 旧版源码里重译后误校验了旧译文（bug），这里按设计意图校验重译结果。
fn verify_with_retry(
    env: &mut Env,
    source: &str,
    translated: String,
) -> Result<Verified, TranslateError> {
    let verify = env.verify;
    if let Err(error) = verify.verify(source, &translated) {
        env.log_pair(source, &translated);
        env.log_ts(format!("{error}，正在尝试重新翻译..."));
        let retranslated = env.translate_single(source, false, true)?;
        match verify.verify(source, &retranslated) {
            Ok(()) => {
                env.add_history(source, &retranslated);
                return Ok(Verified::Ok(retranslated));
            }
            Err(error) => {
                env.log_pair(source, &retranslated);
                env.log_ts(format!("{error},重试翻译仍未达标，记录到错误列表。"));
                return Ok(Verified::Failed(retranslated));
            }
        }
    }
    env.add_history(source, &translated);
    Ok(Verified::Ok(translated))
}

struct BatchOutcome {
    key: String,
    source: String,
    log_source: String,
    verified: Verified,
}

fn process_batch_task(
    env: &mut Env,
    task: &BatchTask<String>,
    kind: StoreKind,
) -> Result<Vec<BatchOutcome>, TranslateError> {
    let results: Option<Vec<String>> = if task.values.len() == 1 {
        Some(vec![env.translate_single(&task.values[0], true, false)?])
    } else {
        env.translate_mult(&task.values, true)?
    };
    let mut outcomes = Vec::with_capacity(task.values.len());
    match results {
        None => {
            env.log_ts("批量翻译换行数量不匹配，改为逐条翻译。");
            for i in 0..task.values.len() {
                let single = env.translate_single(&task.values[i], true, false)?;
                let verified = verify_with_retry(env, &task.values[i], single)?;
                outcomes.push(BatchOutcome {
                    key: task.keys[i].clone(),
                    source: task.values[i].clone(),
                    log_source: task.values[i].clone(),
                    verified,
                });
            }
        }
        Some(list) => {
            for i in 0..task.values.len() {
                let verified = verify_with_retry(env, &task.values[i], list[i].clone())?;
                let log_source = if kind == StoreKind::Kv {
                    task.keys[i].clone()
                } else {
                    task.values[i].clone()
                };
                outcomes.push(BatchOutcome {
                    key: task.keys[i].clone(),
                    source: task.values[i].clone(),
                    log_source,
                    verified,
                });
            }
        }
    }
    Ok(outcomes)
}

fn save_store(
    env: &Env,
    data: &AnyData,
    kind: StoreKind,
    success: bool,
) -> Result<(), TranslateError> {
    let label = if success { "翻译成功" } else { "翻译失败" };
    save_with_retry(env, label, || match (data, kind) {
        (AnyData::Kv(kv), StoreKind::Kv) => {
            if success {
                kv.save_successful()
            } else {
                kv.save_failed()
            }
        }
        (AnyData::Tpp(tpp), StoreKind::Tpp) => {
            if success {
                tpp.save_successful()
            } else {
                tpp.save_failed()
            }
        }
        _ => Ok(()),
    })
}

fn commit_batch(
    env: &mut Env,
    data: &mut AnyData,
    kind: StoreKind,
    outcomes: Vec<BatchOutcome>,
) {
    let entries = outcomes.len();
    let mut changed_success = false;
    let mut changed_failed = false;
    for outcome in outcomes {
        match outcome.verified {
            Verified::Ok(text) => {
                match (&mut *data, kind) {
                    (AnyData::Kv(kv), StoreKind::Kv) => {
                        kv.successful.insert(outcome.key.clone(), text.clone());
                    }
                    (AnyData::Tpp(tpp), StoreKind::Tpp) => {
                        tpp.successful.insert(outcome.key.clone(), text.clone());
                    }
                    _ => {}
                }
                env.add_history(&outcome.source, &text);
                env.log_pair(&outcome.log_source, &text);
                changed_success = true;
            }
            Verified::Failed(text) => {
                match (&mut *data, kind) {
                    (AnyData::Kv(kv), StoreKind::Kv) => {
                        kv.failed.insert(outcome.key.clone(), text);
                    }
                    (AnyData::Tpp(tpp), StoreKind::Tpp) => {
                        tpp.failed.insert(outcome.key.clone(), text);
                    }
                    _ => {}
                }
                changed_failed = true;
            }
        }
        calculate_progress(env, data);
    }
    env.record_speed(entries);
    if changed_success {
        if let Err(e) = save_store(env, data, kind, true) {
            env.log_ts(e.message());
        }
    }
    if changed_failed {
        if let Err(e) = save_store(env, data, kind, false) {
            env.log_ts(e.message());
        }
    }
}

fn kv_or_tpp_pass(
    env: &mut Env,
    data: &mut AnyData,
    replaces: &[(String, String)],
    kind: StoreKind,
    workers: usize,
) -> Result<(), TranslateError> {
    const MAX_LEN: usize = 100;
    let items: Vec<(String, String)> = match (&*data, kind) {
        (AnyData::Kv(kv), StoreKind::Kv) => kv
            .untranslated
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        (AnyData::Tpp(tpp), StoreKind::Tpp) => tpp
            .untranslated
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        _ => return Ok(()),
    };
    let tasks = build_batch_tasks(&items, replaces, MAX_LEN, true);
    let base = env.clone();
    let cancel = env.cancel.clone();
    run_parallel(
        tasks,
        workers,
        &cancel,
        &base,
        |_idx, task, local| process_batch_task(local, task, kind),
        |event| match event {
            PoolEvent::Result(_idx, outcomes) => {
                commit_batch(env, data, kind, outcomes);
                Ok(())
            }
            PoolEvent::Tick => {
                env.tick_speed();
                Ok(())
            }
        },
    )
}

// ───────────────────────────── SRT ─────────────────────────────

struct SrtTask {
    key: i32,
    value: SrtItem,
    source: String,
}

struct SrtOutcome {
    key: i32,
    value: SrtItem,
    source: String,
    result: String,
    failed: bool,
}

fn process_srt_task(env: &mut Env, task: &SrtTask) -> Result<SrtOutcome, TranslateError> {
    let source = &task.source;
    let mut result = env.translate_no_reset(source, true, TryKind::Single)?;
    let mut failed = false;
    if let Err(error) = env.verify.verify(source, &result) {
        env.log_pair(source, &result);
        env.log_ts(format!("{error}，正在尝试重新翻译..."));
        result = env.translate_no_reset(source, true, TryKind::Retry)?;
        if let Err(error2) = env.verify.verify(source, &result) {
            env.log_pair(source, &result);
            env.log_ts(format!("{error2},重试翻译仍未达标，记录到错误列表。"));
            failed = true;
        }
    }
    if !failed {
        env.add_history(source, &result);
    }
    Ok(SrtOutcome {
        key: task.key,
        value: task.value.clone(),
        source: source.clone(),
        result,
        failed,
    })
}

fn srt_pass(
    env: &mut Env,
    data: &mut AnyData,
    replaces: &[(String, String)],
    workers: usize,
) -> Result<(), TranslateError> {
    let items: Vec<SrtTask> = match data {
        AnyData::Srt(srt) => srt
            .untranslated
            .iter()
            .map(|(k, v)| SrtTask {
                key: *k,
                value: v.clone(),
                source: apply_replaces(&v.text, replaces),
            })
            .collect(),
        _ => return Ok(()),
    };
    let base = env.clone();
    let cancel = env.cancel.clone();
    run_parallel(
        items,
        workers,
        &cancel,
        &base,
        |_idx, task, local| process_srt_task(local, task),
        |event| match event {
            PoolEvent::Tick => {
                env.tick_speed();
                Ok(())
            }
            PoolEvent::Result(_idx, outcome) => {
                let AnyData::Srt(srt) = data else {
                    return Ok(());
                };
                if outcome.failed {
                    let mut failed = outcome.value;
                    failed.text = outcome.result;
                    srt.failed.insert(outcome.key, failed);
                    if let Err(e) = save_with_retry(env, "翻译失败", || srt.save_failed()) {
                        env.log_ts(e.message());
                    }
                } else {
                    let mut translated = outcome.value;
                    translated.text = outcome.result.clone();
                    srt.successful.insert(outcome.key, translated);
                    if let Err(e) = save_with_retry(env, "翻译成功", || srt.save_successful()) {
                        env.log_ts(e.message());
                    }
                    env.add_history(&outcome.source, &outcome.result);
                    env.log_pair(&outcome.source, &outcome.result);
                }
                env.emit(EngineEvent::Progress(srt.progress()));
                env.record_speed(1);
                Ok(())
            }
        },
    )
}

// ───────────────────────────── TXT ─────────────────────────────

struct TxtOutcome {
    key: i64,
    source: String,
    result: String,
    failed: bool,
}

fn txt_verify(
    env: &mut Env,
    key: i64,
    source: &str,
    mut result: String,
) -> Result<TxtOutcome, TranslateError> {
    let mut failed = false;
    if let Err(error) = env.verify.verify(source, &result) {
        env.log_pair(source, &result);
        env.log_ts(format!("{error}，正在尝试重新翻译..."));
        result = env.translate_no_reset(source, true, TryKind::Retry)?;
        if let Err(error2) = env.verify.verify(source, &result) {
            env.log_pair(source, &result);
            env.log_ts(format!("{error2},重试翻译仍未达标，记录到错误列表。"));
            failed = true;
        }
    }
    if !failed {
        env.add_history(source, &result);
    }
    Ok(TxtOutcome {
        key,
        source: source.to_string(),
        result,
        failed,
    })
}

fn process_txt_task(
    env: &mut Env,
    task: &BatchTask<i64>,
) -> Result<Vec<TxtOutcome>, TranslateError> {
    let results: Vec<String> = if task.values.len() == 1 {
        vec![env.translate_no_reset(&task.values[0], true, TryKind::Single)?]
    } else {
        let source_data = task.values.join("\n");
        let result_mult = env.translate_no_reset(&source_data, true, TryKind::Mult)?;
        result_mult.split('\n').map(|s| s.to_string()).collect()
    };
    let mut outcomes = Vec::with_capacity(task.values.len());
    if results.len() != task.values.len() {
        env.log_ts("批量翻译换行数量不匹配，改为逐条翻译。");
        for i in 0..task.values.len() {
            let single = env.translate_no_reset(&task.values[i], true, TryKind::Single)?;
            outcomes.push(txt_verify(env, task.keys[i], &task.values[i], single)?);
        }
    } else {
        for i in 0..task.values.len() {
            outcomes.push(txt_verify(
                env,
                task.keys[i],
                &task.values[i],
                results[i].clone(),
            )?);
        }
    }
    Ok(outcomes)
}

fn txt_pass(
    env: &mut Env,
    data: &mut AnyData,
    replaces: &[(String, String)],
    workers: usize,
) -> Result<(), TranslateError> {
    const MAX_LEN: usize = 200;
    let items: Vec<(i64, String)> = match data {
        AnyData::Txt(txt) => txt
            .untranslated
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect(),
        _ => return Ok(()),
    };
    let tasks = build_batch_tasks(&items, replaces, MAX_LEN, false);
    let base = env.clone();
    let cancel = env.cancel.clone();
    run_parallel(
        tasks,
        workers,
        &cancel,
        &base,
        |_idx, task, local| process_txt_task(local, task),
        |event| match event {
            PoolEvent::Tick => {
                env.tick_speed();
                Ok(())
            }
            PoolEvent::Result(_idx, outcomes) => {
                let entries = outcomes.len();
                let mut changed_success = false;
                let mut changed_failed = false;
                for outcome in outcomes {
                    {
                        let AnyData::Txt(txt) = &mut *data else {
                            return Ok(());
                        };
                        if outcome.failed {
                            txt.failed.insert(outcome.key, outcome.result.clone());
                            changed_failed = true;
                        } else {
                            txt.successful.insert(outcome.key, outcome.result.clone());
                            changed_success = true;
                        }
                    }
                    if !outcome.failed {
                        env.add_history(&outcome.source, &outcome.result);
                        env.log_pair(&outcome.source, &outcome.result);
                    }
                    calculate_progress(env, data);
                }
                env.record_speed(entries);
                if changed_success {
                    if let Err(e) = save_with_retry(env, "翻译成功", || {
                        let AnyData::Txt(txt) = &*data else {
                            return Ok(());
                        };
                        txt.save_successful()
                    }) {
                        env.log_ts(e.message());
                    }
                }
                if changed_failed {
                    if let Err(e) = save_with_retry(env, "翻译失败", || {
                        let AnyData::Txt(txt) = &*data else {
                            return Ok(());
                        };
                        txt.save_failed()
                    }) {
                        env.log_ts(e.message());
                    }
                }
                Ok(())
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct NoopComm;

    impl Communicator for NoopComm {
        fn translate(
            &self,
            _model_params: &TranslateParams,
            _headers: &[ExampleDialogue],
            _histories: &[ExampleDialogue],
            _input_text: &str,
            _cancelled: &dyn Fn() -> bool,
        ) -> Result<(String, f64), TranslateError> {
            Err(TranslateError::Known("unused".into()))
        }
    }

    #[test]
    fn run_parallel_uses_multiple_workers() {
        let cfg = RunConfig {
            dic_name: "test".into(),
            file_name: "test".into(),
            kind: TranslateDataType::Txt,
            template_name: String::new(),
            template: TemplateConfigData::default(),
            template_dic_name: String::new(),
            template_dic_dir: std::path::PathBuf::new(),
            replaces: Vec::new(),
            communicator: CommunicatorConfig::default(),
            set: ConfigSaveSet::default(),
        };
        let emit = |_ev: EngineEvent| {};
        let env = Env {
            cfg: &cfg,
            comm: Arc::new(NoopComm),
            emit: &emit,
            cancel: CancelFlag::new(),
            example: Vec::new(),
            verify: VerifyRule::None,
            history: VecDeque::new(),
            speed: SpeedMeter::new(),
        };
        let active = AtomicUsize::new(0);
        let max_active = AtomicUsize::new(0);
        let mut collected = Vec::new();
        run_parallel(
            (0..8usize).collect::<Vec<_>>(),
            4,
            &env.cancel,
            &env,
            |idx, _task, _env| {
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                max_active.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(60));
                active.fetch_sub(1, Ordering::SeqCst);
                Ok(idx)
            },
            |event| {
                if let PoolEvent::Result(_idx, value) = event {
                    collected.push(value);
                }
                Ok(())
            },
        )
        .unwrap();
        collected.sort_unstable();
        assert_eq!(collected, (0..8usize).collect::<Vec<_>>());
        assert!(
            max_active.load(Ordering::SeqCst) >= 2,
            "任务应并发执行，实际最大并发 {}",
            max_active.load(Ordering::SeqCst)
        );
        assert!(max_active.load(Ordering::SeqCst) <= 4);
    }
}
