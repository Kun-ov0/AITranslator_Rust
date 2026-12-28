//! 翻译通讯器：OpenAI 兼容接口（阻塞式 HTTP）；本地 LLama 推理暂未接入。

use std::time::{Duration, Instant};

use crate::core::config::{CommunicatorConfig, CommunicatorType, ExampleDialogue, TranslateParams};
use crate::engine::prompt::{self, ChatRequest};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateError {
    /// 用户按下暂停（对应旧版 `KnownException("按下暂停按钮")`）。
    Cancelled,
    /// 已知错误：文案直接展示 / 写入日志。
    Known(String),
}

impl TranslateError {
    pub fn message(&self) -> String {
        match self {
            TranslateError::Cancelled => "按下暂停按钮".into(),
            TranslateError::Known(m) => m.clone(),
        }
    }
}

pub type TranslateResult<T> = std::result::Result<T, TranslateError>;

pub trait Communicator: Send + Sync {
    /// 发送一次对话请求，返回（译文, 速度 token/s）。
    fn translate(
        &self,
        model_params: &TranslateParams,
        headers: &[ExampleDialogue],
        histories: &[ExampleDialogue],
        input_text: &str,
        cancelled: &dyn Fn() -> bool,
    ) -> TranslateResult<(String, f64)>;
}

/// 可中断的等待（默认 1 秒）；返回 false 表示期间被取消。
fn sleep_cancel(total_ms: u64, cancelled: &dyn Fn() -> bool) -> bool {
    let mut remaining = total_ms;
    while remaining > 0 {
        if cancelled() {
            return false;
        }
        let step = remaining.min(100);
        std::thread::sleep(Duration::from_millis(step));
        remaining -= step;
    }
    !cancelled()
}

// ───────────────────────────── OpenAI 兼容 ─────────────────────────────

pub struct OpenAiCommunicator {
    client: reqwest::blocking::Client,
    url: String,
    api_key: String,
    model: String,
    expended: String,
}

impl OpenAiCommunicator {
    pub fn new(cfg: &CommunicatorConfig) -> TranslateResult<Self> {
        let base = cfg.server_url.trim().trim_end_matches('/');
        if base.is_empty() {
            return Err(TranslateError::Known(
                "请先填写服务地址（ServerURL）".into(),
            ));
        }
        let url = format!("{base}/chat/completions");
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(TranslateError::Known(format!(
                "服务地址格式不正确：{}",
                cfg.server_url
            )));
        }
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(600))
            .connect_timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| TranslateError::Known(format!("创建 HTTP 客户端失败：{e}")))?;
        Ok(Self {
            client,
            url,
            api_key: cfg.api_key.trim().to_string(),
            model: cfg.model.trim().to_string(),
            expended: cfg.expended_params.clone(),
        })
    }
}

impl Communicator for OpenAiCommunicator {
    fn translate(
        &self,
        model_params: &TranslateParams,
        headers: &[ExampleDialogue],
        histories: &[ExampleDialogue],
        input_text: &str,
        cancelled: &dyn Fn() -> bool,
    ) -> TranslateResult<(String, f64)> {
        let mut messages: Vec<ExampleDialogue> =
            Vec::with_capacity(headers.len() + histories.len() + 1);
        messages.extend_from_slice(headers);
        messages.extend_from_slice(histories);
        messages.push(ExampleDialogue::new("user", input_text));

        let request = ChatRequest::new(&self.model, model_params, messages);
        let body = request
            .to_request_json(&self.expended)
            .map_err(|e| TranslateError::Known(format!("构造请求失败：{e}")))?;

        let mut try_count = 0u32;
        loop {
            if cancelled() {
                return Err(TranslateError::Cancelled);
            }
            let started = Instant::now();
            let mut builder = self
                .client
                .post(&self.url)
                .header(
                    reqwest::header::CONTENT_TYPE,
                    "application/json; charset=utf-8",
                )
                .body(body.clone());
            if !self.api_key.is_empty() {
                builder = builder.header(
                    reqwest::header::AUTHORIZATION,
                    format!("Bearer {}", self.api_key),
                );
            }
            match builder.send() {
                Ok(resp) => {
                    let status = resp.status();
                    let text = resp.text().unwrap_or_default();
                    let elapsed = started.elapsed().as_millis();
                    if status == reqwest::StatusCode::OK {
                        match prompt::parse_response(&text) {
                            Ok((content, tokens)) => {
                                let speed = prompt::tokens_per_second(tokens, elapsed);
                                return Ok((content, speed));
                            }
                            Err(msg) => {
                                try_count += 1;
                                // 旧版记录日志后继续重试；这里同样重试，但限制次数，避免死循环。
                                if try_count >= 3 {
                                    return Err(TranslateError::Known(format!(
                                        "错误:解析返回数据失败 {msg} 返回数据为:{text}"
                                    )));
                                }
                                if !sleep_cancel(1, cancelled) {
                                    return Err(TranslateError::Cancelled);
                                }
                            }
                        }
                    } else {
                        let shown = if text.trim().is_empty() {
                            "NULL".to_string()
                        } else {
                            text.clone()
                        };
                        try_count += 1;
                        if try_count >= 3 {
                            return Err(TranslateError::Known(format!(
                                "服务回复状态错误[{}],返回数据为:{}",
                                status.as_u16(),
                                shown
                            )));
                        }
                        if !sleep_cancel(1, cancelled) {
                            return Err(TranslateError::Cancelled);
                        }
                    }
                }
                Err(err) => {
                    if cancelled() {
                        return Err(TranslateError::Cancelled);
                    }
                    try_count += 1;
                    if err.is_timeout() {
                        if try_count >= 3 {
                            return Err(TranslateError::Known("错误:多次接收数据超时".into()));
                        }
                    } else if err.is_connect() {
                        if try_count >= 3 {
                            return Err(TranslateError::Known("错误:多次连接服务失败".into()));
                        }
                    } else if try_count >= 3 {
                        return Err(TranslateError::Known(format!(
                            "错误:{}",
                            friendly_reqwest_error(&err)
                        )));
                    }
                    if !sleep_cancel(1, cancelled) {
                        return Err(TranslateError::Cancelled);
                    }
                }
            }
        }
    }
}

fn friendly_reqwest_error(err: &reqwest::Error) -> String {
    let mut msg = err.to_string();
    let mut source: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(err);
    while let Some(s) = source {
        msg = s.to_string();
        source = s.source();
    }
    msg
}

// ───────────────────────────── 本地 LLama（占位） ─────────────────────────────

/// 本地 GGUF 推理依赖 llama.cpp 绑定，当前版本未接入；选择 LLama 时会给出明确提示。
pub struct LlamaCommunicator;

impl Communicator for LlamaCommunicator {
    fn translate(
        &self,
        _model_params: &TranslateParams,
        _headers: &[ExampleDialogue],
        _histories: &[ExampleDialogue],
        _input_text: &str,
        _cancelled: &dyn Fn() -> bool,
    ) -> TranslateResult<(String, f64)> {
        Err(TranslateError::Known(
            "当前版本尚未接入本地模型推理，请在「模型」中选择 OpenAI 兼容接口".into(),
        ))
    }
}

pub fn build_communicator(
    cfg: &CommunicatorConfig,
) -> TranslateResult<std::sync::Arc<dyn Communicator>> {
    match cfg.communicator_type {
        CommunicatorType::OpenAi => Ok(std::sync::Arc::new(OpenAiCommunicator::new(cfg)?)),
        CommunicatorType::Llama => Ok(std::sync::Arc::new(LlamaCommunicator)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_before_send_returns_cancelled() {
        let cfg = CommunicatorConfig {
            server_url: "http://127.0.0.1:1".into(),
            ..Default::default()
        };
        let comm = OpenAiCommunicator::new(&cfg).unwrap();
        let res = comm.translate(&TranslateParams::default(), &[], &[], "hi", &|| true);
        assert_eq!(res.unwrap_err(), TranslateError::Cancelled);
    }

    #[test]
    fn invalid_url_is_reported() {
        let cfg = CommunicatorConfig {
            server_url: "127.0.0.1:5000".into(),
            ..Default::default()
        };
        assert!(OpenAiCommunicator::new(&cfg).is_err());
    }
}
