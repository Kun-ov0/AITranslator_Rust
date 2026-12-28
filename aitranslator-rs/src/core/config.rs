//! 配置模型、枚举与 JSON 约定（字段名与原版 Newtonsoft 序列化结果一致）。

use serde::{Deserialize, Serialize};

// ───────────────────────────── 枚举（JSON 中存为整数） ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(into = "u8", try_from = "u8")]
#[repr(u8)]
pub enum TaskState {
    #[default]
    Initialized = 0,
    Cleaning = 1,
    WaitTranslate = 2,
    Translating = 3,
    WaitPause = 4,
    Pause = 5,
    WaitMerge = 6,
    Merging = 7,
    Completed = 8,
}

impl From<TaskState> for u8 {
    fn from(s: TaskState) -> u8 {
        s as u8
    }
}
impl TryFrom<u8> for TaskState {
    type Error = String;
    fn try_from(v: u8) -> Result<Self, Self::Error> {
        Ok(match v {
            0 => TaskState::Initialized,
            1 => TaskState::Cleaning,
            2 => TaskState::WaitTranslate,
            3 => TaskState::Translating,
            4 => TaskState::WaitPause,
            5 => TaskState::Pause,
            6 => TaskState::WaitMerge,
            7 => TaskState::Merging,
            8 => TaskState::Completed,
            other => return Err(format!("未知任务状态: {other}")),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(into = "u8", try_from = "u8")]
#[repr(u8)]
pub enum TranslateDataType {
    #[default]
    Unknow = 0,
    Kv = 1,
    Tpp = 2,
    Srt = 3,
    Txt = 4,
}

impl From<TranslateDataType> for u8 {
    fn from(t: TranslateDataType) -> u8 {
        t as u8
    }
}
impl TryFrom<u8> for TranslateDataType {
    type Error = String;
    fn try_from(v: u8) -> Result<Self, Self::Error> {
        Ok(match v {
            0 => TranslateDataType::Unknow,
            1 => TranslateDataType::Kv,
            2 => TranslateDataType::Tpp,
            3 => TranslateDataType::Srt,
            4 => TranslateDataType::Txt,
            other => return Err(format!("未知文件类型: {other}")),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(into = "u8", try_from = "u8")]
#[repr(u8)]
pub enum CommunicatorType {
    #[default]
    Llama = 0,
    OpenAi = 1,
}

impl From<CommunicatorType> for u8 {
    fn from(t: CommunicatorType) -> u8 {
        t as u8
    }
}
impl TryFrom<u8> for CommunicatorType {
    type Error = String;
    fn try_from(v: u8) -> Result<Self, Self::Error> {
        Ok(match v {
            0 => CommunicatorType::Llama,
            1 => CommunicatorType::OpenAi,
            other => return Err(format!("未知通讯器类型: {other}")),
        })
    }
}

/// 模板类型（对应旧版 `TemplateType`）。仅用于路径解析，不落盘。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateKind {
    Prompt,
    Replace,
    Clean,
    Verification,
    Instruct,
    Communicator,
}

// ───────────────────────────── 翻译参数 ─────────────────────────────

fn default_top_p() -> f64 {
    0.9
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TranslateParams {
    #[serde(rename = "MaxTokens")]
    pub max_tokens: u32,
    #[serde(rename = "Temperature")]
    pub temperature: f64,
    #[serde(rename = "FrequencyPenalty")]
    pub frequency_penalty: f64,
    #[serde(rename = "PresencePenalty")]
    pub presence_penalty: f64,
    #[serde(rename = "TopP")]
    pub top_p: f64,
    #[serde(rename = "Stops")]
    pub stops: Vec<String>,
}

impl Default for TranslateParams {
    fn default() -> Self {
        Self {
            max_tokens: 0,
            temperature: 0.0,
            frequency_penalty: 0.0,
            presence_penalty: 0.0,
            top_p: default_top_p(),
            stops: Vec::new(),
        }
    }
}

impl TranslateParams {
    /// 夹取到模型可接受的区间（对应旧版 `VerifyData`）。
    pub fn verify(&mut self) {
        if self.max_tokens > 8192 {
            self.max_tokens = 8192;
        }
        self.temperature = self.temperature.clamp(0.0, 2.0);
        self.frequency_penalty = self.frequency_penalty.clamp(-2.0, 2.0);
        self.presence_penalty = self.presence_penalty.clamp(-2.0, 2.0);
        self.top_p = self.top_p.clamp(0.0, 1.0);
    }
}

/// 一份翻译模板配置（`模板/*.json`）。
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TemplateConfigData {
    #[serde(rename = "TemplateDic")]
    pub template_dic: Option<String>,
    #[serde(rename = "PromptTemplate")]
    pub prompt_template: Option<String>,
    #[serde(rename = "ReplaceTemplate")]
    pub replace_template: Option<String>,
    #[serde(rename = "VerificationTemplate")]
    pub verification_template: Option<String>,
    #[serde(rename = "CleanTemplate")]
    pub clean_template: Option<String>,
    #[serde(rename = "HistoryCount")]
    pub history_count: i32,
    #[serde(rename = "TranslatePrams_FirstMult")]
    pub params_first_mult: TranslateParams,
    #[serde(rename = "TranslatePrams_FirstSingle")]
    pub params_first_single: TranslateParams,
    #[serde(rename = "TranslatePrams_Retry")]
    pub params_retry: TranslateParams,
}

impl TemplateConfigData {
    pub fn verify(&mut self) {
        self.params_first_mult.verify();
        self.params_first_single.verify();
        self.params_retry.verify();
        self.history_count = self.history_count.clamp(0, 50);
    }
}

// ───────────────────────────── 基础配置 Config.json ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ConfigSaveSet {
    #[serde(rename = "DefaultTemplate_MTool")]
    pub default_template_mtool: String,
    #[serde(rename = "DefaultTemplate_Tpp")]
    pub default_template_tpp: String,
    #[serde(rename = "DefaultTemplate_Srt")]
    pub default_template_srt: String,
    #[serde(rename = "DefaultTemplate_Txt")]
    pub default_template_txt: String,
    #[serde(rename = "TranslateFailedAgain")]
    pub translate_failed_again: bool,
    #[serde(rename = "TranslateFailedTimes")]
    pub translate_failed_times: u32,
    #[serde(rename = "AutoShutdown")]
    pub auto_shutdown: bool,
    /// 翻译并发线程数，对应旧版 MTool-Translator 的并发翻译设置。
    #[serde(rename = "MaxWorkers")]
    pub max_workers: u32,
}

impl Default for ConfigSaveSet {
    fn default() -> Self {
        Self {
            default_template_mtool: "游戏 日→中 ChatML".into(),
            default_template_tpp: "游戏 日→中 ChatML".into(),
            default_template_srt: "字幕 日→中 ChatML".into(),
            default_template_txt: "文本 日→中 ChatML".into(),
            translate_failed_again: false,
            translate_failed_times: 3, // 0 在旧版配置里会被忽略，默认按 3 处理
            auto_shutdown: false,
            max_workers: 8,
        }
    }
}

impl ConfigSaveSet {
    /// 旧配置里 `TranslateFailedTimes: 0` 是 Ignore 掉的默认值，按界面默认 3 处理。
    pub fn retry_times(&self) -> u32 {
        if self.translate_failed_times == 0 {
            3
        } else {
            self.translate_failed_times
        }
    }

    /// 实际可用的并发线程数（1–64；配置缺失或为 0 时按默认 8 并发）。
    pub fn worker_count(&self) -> usize {
        if self.max_workers == 0 {
            8
        } else {
            self.max_workers.clamp(1, 64) as usize
        }
    }

    pub fn default_template(&self, kind: TranslateDataType) -> &str {
        match kind {
            TranslateDataType::Kv => &self.default_template_mtool,
            TranslateDataType::Tpp => &self.default_template_tpp,
            TranslateDataType::Srt => &self.default_template_srt,
            TranslateDataType::Txt => &self.default_template_txt,
            TranslateDataType::Unknow => "",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct ConfigSaveBase {
    #[serde(rename = "AgreedStatement")]
    pub agreed_statement: bool,
    #[serde(rename = "Set")]
    pub set: ConfigSaveSet,
    #[serde(
        rename = "DefaultCommunicator",
        skip_serializing_if = "Option::is_none"
    )]
    pub default_communicator: Option<String>,
}

// ───────────────────────────── 任务配置 配置文件.json ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct ConfigSaveTranslate {
    #[serde(rename = "FileName")]
    pub file_name: String,
    #[serde(rename = "TemplateConfig", skip_serializing_if = "Option::is_none")]
    pub template_config: Option<String>,
    #[serde(rename = "TranslateType")]
    pub translate_type: TranslateDataType,
    #[serde(rename = "Progress")]
    pub progress: f64,
    #[serde(rename = "Replaces")]
    pub replaces: serde_json::Map<String, serde_json::Value>,
    #[serde(rename = "State")]
    pub state: TaskState,
}

// ───────────────────────────── 通讯器配置 加载器/*.json ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CommunicatorConfig {
    #[serde(rename = "CommunicatorType")]
    pub communicator_type: CommunicatorType,
    #[serde(rename = "ModelPath")]
    pub model_path: String,
    #[serde(
        rename = "InstructTemplateName",
        skip_serializing_if = "Option::is_none"
    )]
    pub instruct_template_name: Option<String>,
    #[serde(rename = "GpuLayerCount")]
    pub gpu_layer_count: i32,
    #[serde(rename = "ContextSize")]
    pub context_size: u32,
    #[serde(rename = "FlashAttention")]
    pub flash_attention: bool,
    #[serde(rename = "AutoLoadModel")]
    pub auto_load_model: bool,
    #[serde(rename = "Model")]
    pub model: String,
    #[serde(rename = "ApiKey")]
    pub api_key: String,
    #[serde(rename = "ServerURL")]
    pub server_url: String,
    #[serde(rename = "ExpendedParams")]
    pub expended_params: String,
    /// 翻译时自动请求服务端关闭大模型思考模式（默认开启）。
    #[serde(rename = "DisableThinking")]
    pub disable_thinking: bool,
}

impl Default for CommunicatorConfig {
    fn default() -> Self {
        Self {
            communicator_type: CommunicatorType::OpenAi,
            model_path: String::new(),
            instruct_template_name: None,
            gpu_layer_count: 0,
            context_size: 0,
            flash_attention: false,
            auto_load_model: false,
            model: String::new(),
            api_key: String::new(),
            server_url: String::new(),
            expended_params: String::new(),
            disable_thinking: true,
        }
    }
}

impl CommunicatorConfig {
    /// 对应旧版 `IsSame`：内容一致才复用同一个通讯器实例。
    pub fn is_same(&self, other: &Self) -> bool {
        if self.communicator_type != other.communicator_type {
            return false;
        }
        match self.communicator_type {
            CommunicatorType::Llama => {
                self.model_path == other.model_path
                    && self.gpu_layer_count == other.gpu_layer_count
                    && self.context_size == other.context_size
                    && self.flash_attention == other.flash_attention
                    && self.instruct_template_name == other.instruct_template_name
            }
            CommunicatorType::OpenAi => {
                self.model == other.model
                    && self.api_key == other.api_key
                    && self.server_url == other.server_url
                    && self.expended_params == other.expended_params
                    && self.disable_thinking == other.disable_thinking
            }
        }
    }
}

// ───────────────────────────── 对话消息 ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExampleDialogue {
    pub role: String,
    pub content: String,
}

impl ExampleDialogue {
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }
}

/// 任务配置中的 `Replaces` 以 `Map<String, Value>` 存放，这里转成纯字符串表。
pub fn replaces_from_config(cfg: &ConfigSaveTranslate) -> Vec<(String, String)> {
    cfg.replaces
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
        .collect()
}
