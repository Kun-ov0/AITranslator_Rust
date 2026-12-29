//! 视图控件的持久实体：输入框、下拉、滑杆的状态对象，以及参数组复用组件。
//!
//! 这些实体在 `AppRoot::new` 里一次性创建，随数据变化通过 `set_value / set_items` 同步，
//! 不在渲染时重建。

use gpui_kit::{App, AppContext, Entity, Window};

use gpui_kit::component::IndexPath;
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::component::select::{SearchableVec, SelectState};
use gpui_kit::component::slider::SliderState;

use crate::core::config::TranslateParams;

// ───────────────────────────── 参数规格 ─────────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct ParamSpec {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub decimals: usize,
    /// MaxTokens / ContextSize 这类需要吸附到步长整数倍的参数
    pub snap: bool,
}

impl ParamSpec {
    pub fn clamp(&self, v: f64) -> f64 {
        let mut v = if v.is_nan() {
            self.min
        } else {
            v.clamp(self.min, self.max)
        };
        if self.snap {
            v = ((v / self.step).round() * self.step).clamp(self.min, self.max);
        }
        v
    }

    pub fn fmt(&self, v: f64) -> String {
        if self.decimals == 0 {
            format!("{}", v.round() as i64)
        } else {
            format!("{:.*}", self.decimals, v)
        }
    }
}

pub const SPEC_HISTORY: ParamSpec = ParamSpec {
    min: 0.0,
    max: 50.0,
    step: 1.0,
    decimals: 0,
    snap: false,
};
pub const SPEC_MAX_TOKENS: ParamSpec = ParamSpec {
    min: 16.0,
    max: 8192.0,
    step: 16.0,
    decimals: 0,
    snap: true,
};
pub const SPEC_TEMPERATURE: ParamSpec = ParamSpec {
    min: 0.0,
    max: 2.0,
    step: 0.1,
    decimals: 1,
    snap: false,
};
pub const SPEC_FREQUENCY: ParamSpec = ParamSpec {
    min: -2.0,
    max: 2.0,
    step: 0.1,
    decimals: 1,
    snap: false,
};
pub const SPEC_PRESENCE: ParamSpec = ParamSpec {
    min: -2.0,
    max: 2.0,
    step: 0.1,
    decimals: 1,
    snap: false,
};
pub const SPEC_TOP_P: ParamSpec = ParamSpec {
    min: 0.0,
    max: 1.0,
    step: 0.05,
    decimals: 2,
    snap: false,
};
pub const SPEC_RETRY_TIMES: ParamSpec = ParamSpec {
    min: 1.0,
    max: 10.0,
    step: 1.0,
    decimals: 0,
    snap: false,
};
pub const SPEC_CONCURRENCY: ParamSpec = ParamSpec {
    min: 1.0,
    max: 64.0,
    step: 1.0,
    decimals: 0,
    snap: false,
};
pub const SPEC_GPU_LAYERS: ParamSpec = ParamSpec {
    min: 0.0,
    max: 50.0,
    step: 1.0,
    decimals: 0,
    snap: false,
};
pub const SPEC_CONTEXT_SIZE: ParamSpec = ParamSpec {
    min: 512.0,
    max: 16384.0,
    step: 512.0,
    decimals: 0,
    snap: true,
};

// ───────────────────────────── 单个滑杆 + 数字输入 ─────────────────────────────

#[derive(Clone)]
pub struct ParamField {
    pub slider: Entity<SliderState>,
    pub input: Entity<InputState>,
    pub spec: ParamSpec,
}

impl ParamField {
    pub fn new(window: &mut Window, cx: &mut impl AppContext, spec: ParamSpec, value: f64) -> Self {
        let v = spec.clamp(value);
        let slider = cx.new(|_| {
            SliderState::new()
                .min(spec.min as f32)
                .max(spec.max as f32)
                .step(spec.step as f32)
                .default_value(v as f32)
        });
        let text = spec.fmt(v);
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text));
        Self {
            slider,
            input,
            spec,
        }
    }

    /// 同步滑块与输入框的显示值（不触发用户编辑逻辑）。
    pub fn sync(&self, value: f64, window: &mut Window, cx: &mut App) {
        let v = self.spec.clamp(value);
        self.slider
            .update(cx, |s, cx| s.set_value(v as f32, window, cx));
        let text = self.spec.fmt(v);
        self.input.update(cx, |s, cx| {
            if s.value() != text.as_str() {
                s.set_value(text, window, cx);
            }
        });
    }

    pub fn sync_input_only(&self, value: f64, window: &mut Window, cx: &mut App) {
        let text = self.spec.fmt(value);
        self.input.update(cx, |s, cx| {
            if s.value() != text.as_str() {
                s.set_value(text, window, cx);
            }
        });
    }

    pub fn sync_slider_only(&self, value: f64, window: &mut Window, cx: &mut App) {
        self.slider
            .update(cx, |s, cx| s.set_value(value as f32, window, cx));
    }

    pub fn input_text(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }
}

// ───────────────────────────── 参数键与分组 ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKey {
    MaxTokens,
    Temperature,
    FrequencyPenalty,
    PresencePenalty,
    TopP,
}

impl ParamKey {
    pub const ALL: [ParamKey; 5] = [
        ParamKey::MaxTokens,
        ParamKey::Temperature,
        ParamKey::FrequencyPenalty,
        ParamKey::PresencePenalty,
        ParamKey::TopP,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ParamKey::MaxTokens => "MaxTokens",
            ParamKey::Temperature => "Temperature",
            ParamKey::FrequencyPenalty => "Frequency Penalty",
            ParamKey::PresencePenalty => "Presence Penalty",
            ParamKey::TopP => "Top P",
        }
    }

    /// 生成参数的中文说明（展示在输入框下方，可换行）。
    pub fn help(self) -> &'static str {
        match self {
            ParamKey::MaxTokens => "单次回复的最大 Token 数（1–8192），需要为译文留出足够空间。",
            ParamKey::Temperature => "采样温度，越低越稳定，越高越随机；翻译建议 0.2–0.6（0–2）。",
            ParamKey::FrequencyPenalty => "降低重复用词，值越高越少重复（−2–2）。",
            ParamKey::PresencePenalty => "鼓励使用新词，值越高越少复述已有内容（−2–2）。",
            ParamKey::TopP => "核采样阈值，与温度共同控制输出范围（0–1）。",
        }
    }

    pub fn spec(self) -> ParamSpec {
        match self {
            ParamKey::MaxTokens => SPEC_MAX_TOKENS,
            ParamKey::Temperature => SPEC_TEMPERATURE,
            ParamKey::FrequencyPenalty => SPEC_FREQUENCY,
            ParamKey::PresencePenalty => SPEC_PRESENCE,
            ParamKey::TopP => SPEC_TOP_P,
        }
    }

    pub fn get(self, p: &TranslateParams) -> f64 {
        match self {
            ParamKey::MaxTokens => p.max_tokens as f64,
            ParamKey::Temperature => p.temperature,
            ParamKey::FrequencyPenalty => p.frequency_penalty,
            ParamKey::PresencePenalty => p.presence_penalty,
            ParamKey::TopP => p.top_p,
        }
    }

    pub fn set(self, p: &mut TranslateParams, v: f64) {
        let v = self.spec().clamp(v);
        match self {
            ParamKey::MaxTokens => p.max_tokens = v.round() as u32,
            ParamKey::Temperature => p.temperature = v,
            ParamKey::FrequencyPenalty => p.frequency_penalty = v,
            ParamKey::PresencePenalty => p.presence_penalty = v,
            ParamKey::TopP => p.top_p = v,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamGroupId {
    FirstMult,
    FirstSingle,
    Retry,
    Manual,
}

impl ParamGroupId {
    pub const TEMPLATE_GROUPS: [ParamGroupId; 3] = [
        ParamGroupId::FirstMult,
        ParamGroupId::FirstSingle,
        ParamGroupId::Retry,
    ];
}

#[derive(Clone)]
pub struct ParamsGroupVm {
    pub max_tokens: ParamField,
    pub temperature: ParamField,
    pub frequency_penalty: ParamField,
    pub presence_penalty: ParamField,
    pub top_p: ParamField,
    pub stops: Entity<TextareaState>,
}

fn stops_text(stops: &[String]) -> String {
    stops.join("\n")
}

pub fn parse_stops(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

impl ParamsGroupVm {
    pub fn new(window: &mut Window, cx: &mut impl AppContext, params: &TranslateParams) -> Self {
        // 未配置过的参数（如 MaxTokens=0）在界面上按区间下限展示，不写回直到用户修改。
        let max_tokens = {
            let spec = ParamKey::MaxTokens.spec();
            ParamField::new(
                window,
                cx,
                spec,
                spec.clamp(ParamKey::MaxTokens.get(params)),
            )
        };
        let temperature = {
            let spec = ParamKey::Temperature.spec();
            ParamField::new(
                window,
                cx,
                spec,
                spec.clamp(ParamKey::Temperature.get(params)),
            )
        };
        let frequency_penalty = {
            let spec = ParamKey::FrequencyPenalty.spec();
            ParamField::new(
                window,
                cx,
                spec,
                spec.clamp(ParamKey::FrequencyPenalty.get(params)),
            )
        };
        let presence_penalty = {
            let spec = ParamKey::PresencePenalty.spec();
            ParamField::new(
                window,
                cx,
                spec,
                spec.clamp(ParamKey::PresencePenalty.get(params)),
            )
        };
        let top_p = {
            let spec = ParamKey::TopP.spec();
            ParamField::new(window, cx, spec, spec.clamp(ParamKey::TopP.get(params)))
        };
        let stops_text = stops_text(&params.stops);
        let stops = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .default_value(stops_text)
        });
        Self {
            max_tokens,
            temperature,
            frequency_penalty,
            presence_penalty,
            top_p,
            stops,
        }
    }

    pub fn field(&self, key: ParamKey) -> &ParamField {
        match key {
            ParamKey::MaxTokens => &self.max_tokens,
            ParamKey::Temperature => &self.temperature,
            ParamKey::FrequencyPenalty => &self.frequency_penalty,
            ParamKey::PresencePenalty => &self.presence_penalty,
            ParamKey::TopP => &self.top_p,
        }
    }

    pub fn sync(&self, params: &TranslateParams, window: &mut Window, cx: &mut App) {
        for key in ParamKey::ALL {
            let spec = key.spec();
            self.field(key)
                .sync(spec.clamp(key.get(params)), window, cx);
        }
        let text = stops_text(&params.stops);
        self.stops.update(cx, |s, cx| {
            if s.value() != text.as_str() {
                s.set_value(text, window, cx);
            }
        });
    }

    pub fn sync_field(&self, key: ParamKey, value: f64, window: &mut Window, cx: &mut App) {
        self.field(key).sync(value, window, cx);
    }
}

// ───────────────────────────── 下拉工具 ─────────────────────────────

pub fn make_select(
    window: &mut Window,
    cx: &mut impl AppContext,
    items: Vec<String>,
    selected: Option<&str>,
) -> Entity<SelectState<SearchableVec<String>>> {
    let index = selected
        .and_then(|s| items.iter().position(|x| x == s))
        .map(IndexPath::new);
    cx.new(|cx| SelectState::new(SearchableVec::new(items), index, window, cx))
}

/// 重建下拉选项并尽量保留原选中值（找不到时回退第一项）。
pub fn set_select_items(
    state: &Entity<SelectState<SearchableVec<String>>>,
    items: Vec<String>,
    keep: Option<&str>,
    window: &mut Window,
    cx: &mut App,
) {
    let fallback = items.first().cloned();
    let target = keep
        .filter(|k| items.iter().any(|x| x == k))
        .map(|s| s.to_string())
        .or(fallback);
    state.update(cx, |s, cx| {
        s.set_items(SearchableVec::new(items), window, cx);
        if let Some(value) = target {
            s.set_selected_value(&value, window, cx);
        } else {
            s.set_selected_index(None, window, cx);
        }
    });
}

/// 选中指定值（不存在则取消选中）。
pub fn select_value(
    state: &Entity<SelectState<SearchableVec<String>>>,
    value: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let value = value.to_string();
    state.update(cx, |s, cx| {
        if s.selected_value().map(|v| v.as_str()) != Some(value.as_str()) {
            s.set_selected_value(&value, window, cx);
        }
    });
}

fn set_text(state: &Entity<InputState>, text: &str, window: &mut Window, cx: &mut App) {
    state.update(cx, |s, cx| {
        if s.value() != text {
            s.set_value(text.to_string(), window, cx);
        }
    });
}

// ───────────────────────────── 设置视图控件 ─────────────────────────────

pub struct SettingsVm {
    pub sel_mtool: Entity<SelectState<SearchableVec<String>>>,
    pub sel_tpp: Entity<SelectState<SearchableVec<String>>>,
    pub sel_srt: Entity<SelectState<SearchableVec<String>>>,
    pub sel_txt: Entity<SelectState<SearchableVec<String>>>,
    pub retry: ParamField,
    pub concurrency: ParamField,
}

impl SettingsVm {
    pub fn new(
        window: &mut Window,
        cx: &mut impl AppContext,
        config: &crate::core::config::ConfigSaveSet,
        template_names: &[String],
    ) -> Self {
        let names = || template_names.to_vec();
        Self {
            sel_mtool: make_select(window, cx, names(), Some(&config.default_template_mtool)),
            sel_tpp: make_select(window, cx, names(), Some(&config.default_template_tpp)),
            sel_srt: make_select(window, cx, names(), Some(&config.default_template_srt)),
            sel_txt: make_select(window, cx, names(), Some(&config.default_template_txt)),
            retry: ParamField::new(window, cx, SPEC_RETRY_TIMES, config.retry_times() as f64),
            concurrency: ParamField::new(
                window,
                cx,
                SPEC_CONCURRENCY,
                config.worker_count() as f64,
            ),
        }
    }

    pub fn sync(
        &self,
        set: &crate::core::config::ConfigSaveSet,
        window: &mut Window,
        cx: &mut App,
    ) {
        let pairs: [(&Entity<SelectState<SearchableVec<String>>>, &str); 4] = [
            (&self.sel_mtool, &set.default_template_mtool),
            (&self.sel_tpp, &set.default_template_tpp),
            (&self.sel_srt, &set.default_template_srt),
            (&self.sel_txt, &set.default_template_txt),
        ];
        for (state, value) in pairs {
            select_value(state, value, window, cx);
        }
        self.retry.sync(set.retry_times() as f64, window, cx);
        self.concurrency
            .sync(set.worker_count() as f64, window, cx);
    }
}

// ───────────────────────────── 模板视图控件 ─────────────────────────────

pub struct TemplateVm {
    pub sel_config: Entity<SelectState<SearchableVec<String>>>,
    pub sel_dic: Entity<SelectState<SearchableVec<String>>>,
    pub sel_prompt: Entity<SelectState<SearchableVec<String>>>,
    pub sel_replace: Entity<SelectState<SearchableVec<String>>>,
    pub sel_clean: Entity<SelectState<SearchableVec<String>>>,
    pub sel_verify: Entity<SelectState<SearchableVec<String>>>,
    pub history: ParamField,
    pub groups: [ParamsGroupVm; 3],
}

impl TemplateVm {
    pub fn new(
        window: &mut Window,
        cx: &mut impl AppContext,
        config_names: &[String],
        selected_config: Option<&str>,
    ) -> Self {
        let empty = crate::core::config::TranslateParams::default();
        let sel_config = make_select(window, cx, config_names.to_vec(), selected_config);
        let sel_dic = make_select(window, cx, Vec::new(), None);
        let sel_prompt = make_select(window, cx, Vec::new(), None);
        let sel_replace = make_select(window, cx, Vec::new(), None);
        let sel_clean = make_select(window, cx, Vec::new(), None);
        let sel_verify = make_select(window, cx, Vec::new(), None);
        let history = ParamField::new(window, cx, SPEC_HISTORY, 0.0);
        let g0 = ParamsGroupVm::new(window, cx, &empty);
        let g1 = ParamsGroupVm::new(window, cx, &empty);
        let g2 = ParamsGroupVm::new(window, cx, &empty);
        Self {
            sel_config,
            sel_dic,
            sel_prompt,
            sel_replace,
            sel_clean,
            sel_verify,
            history,
            groups: [g0, g1, g2],
        }
    }

    pub fn group(&self, id: ParamGroupId) -> &ParamsGroupVm {
        match id {
            ParamGroupId::FirstMult => &self.groups[0],
            ParamGroupId::FirstSingle => &self.groups[1],
            ParamGroupId::Retry | ParamGroupId::Manual => &self.groups[2],
        }
    }
}

// ───────────────────────────── 模型面板控件 ─────────────────────────────

pub struct CommVm {
    pub sel_mode: Entity<SelectState<SearchableVec<String>>>,
    pub server_url: Entity<InputState>,
    pub api_key: Entity<InputState>,
    pub model: Entity<InputState>,
    pub extra: Entity<TextareaState>,
    pub sel_instruct: Entity<SelectState<SearchableVec<String>>>,
    pub gpu: ParamField,
    pub ctx: ParamField,
    pub sel_preset: Entity<SelectState<SearchableVec<String>>>,
}

pub const MODE_BUILTIN: &str = "内置加载器";
pub const MODE_OPENAI: &str = "OpenAI";

impl CommVm {
    pub fn new(
        window: &mut Window,
        cx: &mut impl AppContext,
        cfg: &crate::core::config::CommunicatorConfig,
        instructs: &[String],
        presets: &[String],
        preset: Option<&str>,
    ) -> Self {
        let mode = match cfg.communicator_type {
            crate::core::config::CommunicatorType::Llama => MODE_BUILTIN,
            crate::core::config::CommunicatorType::OpenAi => MODE_OPENAI,
        };
        let gpu_value = cfg.gpu_layer_count.clamp(0, 50) as f64;
        let ctx_value = if cfg.context_size == 0 {
            2048.0
        } else {
            cfg.context_size as f64
        };
        Self {
            sel_mode: make_select(
                window,
                cx,
                vec![MODE_BUILTIN.to_string(), MODE_OPENAI.to_string()],
                Some(mode),
            ),
            server_url: cx
                .new(|cx| InputState::new(window, cx).default_value(cfg.server_url.clone())),
            api_key: cx.new(|cx| InputState::new(window, cx).default_value(cfg.api_key.clone())),
            model: cx.new(|cx| InputState::new(window, cx).default_value(cfg.model.clone())),
            extra: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(3)
                    .default_value(cfg.expended_params.clone())
            }),
            sel_instruct: make_select(
                window,
                cx,
                instructs.to_vec(),
                cfg.instruct_template_name
                    .as_deref()
                    .or_else(|| instructs.first().map(|s| s.as_str())),
            ),
            gpu: ParamField::new(window, cx, SPEC_GPU_LAYERS, gpu_value),
            ctx: ParamField::new(window, cx, SPEC_CONTEXT_SIZE, ctx_value),
            sel_preset: make_select(window, cx, presets.to_vec(), preset),
        }
    }

    pub fn sync_form(
        &self,
        cfg: &crate::core::config::CommunicatorConfig,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mode = match cfg.communicator_type {
            crate::core::config::CommunicatorType::Llama => MODE_BUILTIN,
            crate::core::config::CommunicatorType::OpenAi => MODE_OPENAI,
        };
        select_value(&self.sel_mode, mode, window, cx);
        set_text(&self.server_url, &cfg.server_url, window, cx);
        set_text(&self.api_key, &cfg.api_key, window, cx);
        set_text(&self.model, &cfg.model, window, cx);
        self.extra.update(cx, |s, cx| {
            if s.value() != cfg.expended_params.as_str() {
                s.set_value(cfg.expended_params.clone(), window, cx);
            }
        });
        if let Some(name) = cfg.instruct_template_name.as_deref() {
            select_value(&self.sel_instruct, name, window, cx);
        }
        self.gpu
            .sync(cfg.gpu_layer_count.clamp(0, 50) as f64, window, cx);
        let ctx = if cfg.context_size == 0 {
            2048.0
        } else {
            cfg.context_size as f64
        };
        self.ctx.sync(ctx, window, cx);
    }

    /// 从表单读取当前值，写入配置结构。
    pub fn read_form(
        &self,
        base: &crate::core::config::CommunicatorConfig,
        cx: &App,
    ) -> crate::core::config::CommunicatorConfig {
        use crate::core::config::CommunicatorType;
        let mut cfg = base.clone();
        let mode = self
            .sel_mode
            .read(cx)
            .selected_value()
            .map(|s| s.to_string())
            .unwrap_or_default();
        cfg.communicator_type = if mode == MODE_BUILTIN {
            CommunicatorType::Llama
        } else {
            CommunicatorType::OpenAi
        };
        cfg.server_url = self.server_url.read(cx).value().to_string();
        cfg.api_key = self.api_key.read(cx).value().to_string();
        cfg.model = self.model.read(cx).value().to_string();
        cfg.expended_params = self.extra.read(cx).value().to_string();
        cfg.instruct_template_name = self
            .sel_instruct
            .read(cx)
            .selected_value()
            .map(|s| s.to_string());
        cfg.gpu_layer_count = parse_f64(&self.gpu.input_text(cx))
            .map(|v| SPEC_GPU_LAYERS.clamp(v).round() as i32)
            .unwrap_or(cfg.gpu_layer_count);
        cfg.context_size = parse_f64(&self.ctx.input_text(cx))
            .map(|v| SPEC_CONTEXT_SIZE.clamp(v).round() as u32)
            .unwrap_or(cfg.context_size);
        cfg
    }
}

pub fn parse_f64(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

// ───────────────────────────── 手动翻译控件 ─────────────────────────────

pub struct ManualVm {
    pub input: Entity<TextareaState>,
    pub output: String,
    pub error: Option<String>,
    pub busy: bool,
    pub system_prompt: Entity<TextareaState>,
    pub prompt: Entity<InputState>,
    pub params: ParamsGroupVm,
}

pub const DEFAULT_MANUAL_SYSTEM_PROMPT: &str = "你是一个翻译模型，可以流畅通顺地将任何语言翻译成简体中文，并联系上下文正确使用人称代词，不擅自添加原文中没有的代词。";
pub const DEFAULT_MANUAL_USER_PROMPT: &str = "将下面的文本翻译成中文：";

impl ManualVm {
    pub fn new(window: &mut Window, cx: &mut impl AppContext) -> Self {
        let params = TranslateParams {
            max_tokens: 200,
            temperature: 0.7,
            frequency_penalty: 0.0,
            presence_penalty: 0.0,
            top_p: 0.9,
            stops: vec![
                "\n###".into(),
                "\n\n".into(),
                "[PAD151645]".into(),
                "<|im_end|>".into(),
            ],
        };
        let input = cx.new(|cx| TextareaState::new(window, cx).rows(6).placeholder(""));
        let system_prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .default_value(DEFAULT_MANUAL_SYSTEM_PROMPT)
        });
        let prompt =
            cx.new(|cx| InputState::new(window, cx).default_value(DEFAULT_MANUAL_USER_PROMPT));
        let params_vm = ParamsGroupVm::new(window, cx, &params);
        Self {
            input,
            output: String::new(),
            error: None,
            busy: false,
            system_prompt,
            prompt,
            params: params_vm,
        }
    }

    pub fn read_params(&self, cx: &App) -> TranslateParams {
        let mut p = TranslateParams::default();
        for key in ParamKey::ALL {
            let text = self.params.field(key).input_text(cx);
            if let Some(v) = parse_f64(&text) {
                key.set(&mut p, v);
            }
        }
        p.stops = parse_stops(&self.params.stops.read(cx).value());
        p
    }
}
