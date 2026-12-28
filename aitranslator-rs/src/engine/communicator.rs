//! 翻译通讯器：OpenAI 兼容接口（阻塞式 HTTP）；本地 LLama 推理暂未接入。
//!
//! 并发相关的重试策略移植自参考项目 `MTool-Translator`：
//! - 连接超时 5 秒快速失败、读取超时 60 秒，避免单条慢请求长期占住并发槽；
//! - 401/403 授权错误不重试，直接提示；
//! - 429 限流时按 1.5s、3s 退避，其余网络错误按 1s、2s 指数退避并加少量抖动，
//!   避免多个并发线程同时苏醒再次撞限流；
//! - 自动按模型/厂商追加关闭思考模式的请求体参数。

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::core::config::{CommunicatorConfig, CommunicatorType, ExampleDialogue, TranslateParams};
use crate::engine::prompt::{self, ChatRequest};
use crate::engine::thinking;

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

/// 可中断的等待；返回 false 表示期间被取消。
fn sleep_cancel(duration: Duration, cancelled: &dyn Fn() -> bool) -> bool {
    let mut remaining = duration.as_millis() as u64;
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

/// 给重试等待加 ±0..250ms 抖动，错开并发线程的唤醒时刻。
fn with_jitter(delay_ms: u64) -> Duration {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    Duration::from_millis(delay_ms + u64::from(nanos % 250))
}

fn status_hint(status: u16) -> &'static str {
    match status {
        401 => "API Key 无效或已过期，请检查密钥",
        402 => "账户余额不足或欠费，请充值",
        403 => "无权限访问（403）：可能是模型无权限、账户未开通，或 IP 被服务方区域拦截",
        404 => "Base URL 或模型名称错误",
        429 => "请求过于频繁，已被限流，请降低并发数",
        500 => "服务器内部错误，请稍后重试",
        502 => "网关错误，请稍后重试",
        503 => "服务不可用，请稍后重试",
        _ => "服务返回异常",
    }
}

fn status_error(status: reqwest::StatusCode, body: &str) -> String {
    let code = status.as_u16();
    let shown: String = body.trim().chars().take(300).collect();
    if shown.is_empty() {
        format!("服务回复状态错误[{code}]：{}", status_hint(code))
    } else {
        format!("服务回复状态错误[{code}]：{}（{shown}）", status_hint(code))
    }
}

// ───────────────────────────── OpenAI 兼容 ─────────────────────────────

pub struct OpenAiCommunicator {
    client: reqwest::blocking::Client,
    base_url: String,
    url: String,
    api_key: String,
    model: String,
    expended: String,
    disable_thinking: bool,
}

impl OpenAiCommunicator {
    pub fn new(cfg: &CommunicatorConfig) -> TranslateResult<Self> {
        let raw = cfg.server_url.trim();
        if raw.is_empty() {
            return Err(TranslateError::Known(
                "请先填写服务地址（ServerURL）".into(),
            ));
        }
        let base_url = thinking::normalize_base_url(raw);
        let url = format!("{base_url}/chat/completions");
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(TranslateError::Known(format!(
                "服务地址格式不正确：{}",
                cfg.server_url
            )));
        }
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| TranslateError::Known(format!("创建 HTTP 客户端失败：{e}")))?;
        Ok(Self {
            client,
            base_url,
            url,
            api_key: cfg.api_key.trim().to_string(),
            model: cfg.model.trim().to_string(),
            expended: cfg.expended_params.clone(),
            disable_thinking: cfg.disable_thinking,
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
        let no_think = if self.disable_thinking {
            thinking::no_think_fields(&self.model, &self.base_url)
        } else {
            serde_json::Map::new()
        };
        let body = request
            .to_request_json_with_fields(&self.expended, &no_think)
            .map_err(|e| TranslateError::Known(format!("构造请求失败：{e}")))?;

        const MAX_ATTEMPTS: u32 = 3;
        let mut attempt = 0u32;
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
                .header(
                    reqwest::header::USER_AGENT,
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36",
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
                                attempt += 1;
                                if attempt >= MAX_ATTEMPTS {
                                    return Err(TranslateError::Known(format!(
                                        "错误:解析返回数据失败 {msg} 返回数据为:{text}"
                                    )));
                                }
                                if !sleep_cancel(with_jitter(1000), cancelled) {
                                    return Err(TranslateError::Cancelled);
                                }
                            }
                        }
                    } else {
                        // 授权错误重试无意义，直接返回。
                        if matches!(
                            status,
                            reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN
                        ) {
                            return Err(TranslateError::Known(status_error(status, &text)));
                        }
                        attempt += 1;
                        if attempt >= MAX_ATTEMPTS {
                            return Err(TranslateError::Known(status_error(status, &text)));
                        }
                        let base_ms = if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                            1500 * u64::from(attempt)
                        } else {
                            1000 * (1u64 << (attempt - 1))
                        };
                        if !sleep_cancel(with_jitter(base_ms), cancelled) {
                            return Err(TranslateError::Cancelled);
                        }
                    }
                }
                Err(err) => {
                    if cancelled() {
                        return Err(TranslateError::Cancelled);
                    }
                    attempt += 1;
                    if attempt >= MAX_ATTEMPTS {
                        if err.is_timeout() {
                            return Err(TranslateError::Known("错误:多次接收数据超时".into()));
                        }
                        if err.is_connect() {
                            return Err(TranslateError::Known("错误:多次连接服务失败".into()));
                        }
                        return Err(TranslateError::Known(format!(
                            "错误:{}",
                            friendly_reqwest_error(&err)
                        )));
                    }
                    let base_ms = if err.is_timeout() {
                        3000
                    } else {
                        1000 * (1u64 << (attempt - 1))
                    };
                    if !sleep_cancel(with_jitter(base_ms), cancelled) {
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

    #[test]
    fn full_chat_completions_url_is_not_duplicated() {
        let cfg = CommunicatorConfig {
            server_url: "https://example.com/v1/chat/completions".into(),
            ..Default::default()
        };
        let comm = OpenAiCommunicator::new(&cfg).unwrap();
        assert_eq!(comm.url, "https://example.com/v1/chat/completions");
        assert_eq!(comm.base_url, "https://example.com/v1");
    }
}

#[cfg(test)]
mod http_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;

    fn spawn_mock_server() -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 1024];
            let header_end;
            loop {
                let n = stream.read(&mut tmp).unwrap();
                if n == 0 {
                    return;
                }
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    header_end = pos + 4;
                    break;
                }
            }
            let headers = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
            let content_len = headers
                .lines()
                .find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap()))
                .unwrap_or(0);
            while buf.len() < header_end + content_len {
                let n = stream.read(&mut tmp).unwrap();
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
            }
            let body = String::from_utf8_lossy(&buf[header_end..header_end + content_len]).to_string();
            let _ = tx.send(body);
            let response = r#"{"choices":[{"message":{"role":"assistant","content":"你好"}}],"usage":{"completion_tokens":2}}"#;
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.len(),
                response
            );
            stream.write_all(reply.as_bytes()).unwrap();
        });
        (format!("http://{addr}/v1"), rx)
    }

    #[test]
    fn request_body_contains_no_think_fields() {
        let (base, rx) = spawn_mock_server();
        let cfg = CommunicatorConfig {
            server_url: base,
            model: "qwen3.5-plus".into(),
            disable_thinking: true,
            ..Default::default()
        };
        let comm = OpenAiCommunicator::new(&cfg).unwrap();
        let (text, _) = comm
            .translate(&TranslateParams::default(), &[], &[], "你好", &|| false)
            .unwrap();
        assert_eq!(text, "你好");
        let body: serde_json::Value = serde_json::from_str(&rx.recv().unwrap()).unwrap();
        assert_eq!(body.get("enable_thinking"), Some(&serde_json::json!(false)));
        assert_eq!(body.get("model").and_then(|v| v.as_str()), Some("qwen3.5-plus"));
    }

    #[test]
    fn request_body_omits_no_think_fields_when_disabled() {
        let (base, rx) = spawn_mock_server();
        let cfg = CommunicatorConfig {
            server_url: base,
            model: "qwen3.5-plus".into(),
            disable_thinking: false,
            ..Default::default()
        };
        let comm = OpenAiCommunicator::new(&cfg).unwrap();
        comm.translate(&TranslateParams::default(), &[], &[], "你好", &|| false)
            .unwrap();
        let body: serde_json::Value = serde_json::from_str(&rx.recv().unwrap()).unwrap();
        assert!(body.get("enable_thinking").is_none());
    }
}
