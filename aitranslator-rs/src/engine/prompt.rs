//! OpenAI 兼容接口的请求体构造与响应解析。

use serde::{Deserialize, Serialize};

use crate::core::config::{ExampleDialogue, TranslateParams};

/// 对应旧版 `PostDataBase`。字段顺序即序列化顺序。
#[derive(Clone, Debug, Serialize)]
pub struct ChatRequest {
    pub messages: Vec<ExampleDialogue>,
    pub model: String,
    pub max_tokens: u32,
    pub top_p: f64,
    pub temperature: f64,
    pub frequency_penalty: f64,
    pub presence_penalty: f64,
    pub stop: Vec<String>,
}

impl ChatRequest {
    pub fn new(model: &str, params: &TranslateParams, messages: Vec<ExampleDialogue>) -> Self {
        Self {
            messages,
            model: model.to_string(),
            max_tokens: params.max_tokens,
            top_p: params.top_p,
            temperature: params.temperature,
            frequency_penalty: params.frequency_penalty,
            presence_penalty: params.presence_penalty,
            stop: params.stops.clone(),
        }
    }

    /// 序列化为 JSON，并把用户自定义的扩展参数（已是 `"k":"v",...` 片段）合并到请求体顶层。
    /// 对应旧版 `PostDataNormal.ToString()`。
    pub fn to_request_json(&self, expended: &str) -> Result<String, serde_json::Error> {
        self.to_request_json_with_fields(expended, &serde_json::Map::new())
    }

    /// 合并扩展参数，并追加自动生成的顶层字段（如关闭思考模式参数）。
    /// 自动字段优先级最高，会覆盖用户手填的同名参数，避免出现重复 JSON 键。
    pub fn to_request_json_with_fields(
        &self,
        expended: &str,
        fields: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<String, serde_json::Error> {
        let expanded = expended.trim();
        let parsed_extra = if expanded.is_empty() {
            Some(serde_json::Map::new())
        } else {
            match serde_json::from_str::<serde_json::Value>(&format!("{{{expanded}}}")) {
                Ok(serde_json::Value::Object(map)) => Some(map),
                _ => None,
            }
        };

        // 正常情况：字段顺序保持旧版：基础字段 → 扩展参数 → 自动字段。
        if let Some(extra) = parsed_extra {
            let mut base = serde_json::to_value(self)?;
            if let Some(obj) = base.as_object_mut() {
                for (key, value) in extra {
                    obj.insert(key, value);
                }
                for (key, value) in fields {
                    obj.insert(key.clone(), value.clone());
                }
            }
            return serde_json::to_string(&base);
        }

        // 兼容非法片段：保持旧版字符串裁剪行为，把原文插到最后一个 `}` 前。
        let mut json = serde_json::to_string(self)?;
        let mut tail = String::new();
        if !expanded.is_empty() {
            tail.push(',');
            tail.push_str(expanded);
        }
        for (key, value) in fields {
            tail.push(',');
            tail.push_str(&serde_json::to_string(key)?);
            tail.push(':');
            tail.push_str(&serde_json::to_string(value)?);
        }
        if !tail.is_empty() {
            if let Some(pos) = json.rfind('}') {
                json.insert_str(pos, &tail);
            }
        }
        Ok(json)
    }
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Option<Vec<Choice>>,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Choice {
    message: Option<ResponseMessage>,
}

#[derive(Deserialize)]
struct ResponseMessage {
    content: Option<String>,
}

#[derive(Deserialize)]
struct Usage {
    completion_tokens: Option<f64>,
}

/// 解析响应体，返回（译文, completion_tokens）。
pub fn parse_response(body: &str) -> Result<(String, Option<f64>), String> {
    let parsed: ChatResponse =
        serde_json::from_str(body).map_err(|e| format!("解析返回数据失败：{e}"))?;
    let content = parsed
        .choices
        .as_ref()
        .and_then(|c| c.first())
        .and_then(|c| c.message.as_ref())
        .and_then(|m| m.content.as_ref())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let tokens = parsed.usage.and_then(|u| u.completion_tokens);
    Ok((content, tokens))
}

/// completion_tokens / 秒；与旧版一致，耗时按毫秒整除。
pub fn tokens_per_second(completion_tokens: Option<f64>, elapsed_ms: u128) -> f64 {
    match completion_tokens {
        Some(t) if elapsed_ms > 0 => t / (elapsed_ms as f64 / 1000.0),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_json_matches_legacy_layout() {
        let params = TranslateParams {
            max_tokens: 200,
            temperature: 0.6,
            top_p: 0.9,
            ..Default::default()
        };
        let req = ChatRequest::new("gpt-x", &params, vec![ExampleDialogue::new("user", "hi")]);
        let json = req
            .to_request_json(r#""mode":"instruct","instruction_template":"ChatML""#)
            .unwrap();
        assert!(json.starts_with(r#"{"messages":[{"role":"user","content":"hi"}],"model":"gpt-x","max_tokens":200,"top_p":0.9,"temperature":0.6,"frequency_penalty":0.0,"presence_penalty":0.0,"stop":[]"#));
        assert!(json.ends_with(r#","mode":"instruct","instruction_template":"ChatML"}"#));
        // 无扩展参数时不加逗号
        let plain = req.to_request_json("  ").unwrap();
        assert!(plain.ends_with(r#""stop":[]}"#));
    }

    #[test]
    fn request_json_appends_no_think_fields_last() {
        let params = TranslateParams::default();
        let req = ChatRequest::new("qwen3", &params, vec![]);
        let mut fields = serde_json::Map::new();
        fields.insert("enable_thinking".into(), serde_json::json!(false));
        let json = req
            .to_request_json_with_fields(r#""enable_thinking":true"#, &fields)
            .unwrap();
        assert!(json.ends_with(r#","enable_thinking":false}"#));
        assert_eq!(json.matches("\"enable_thinking\"").count(), 1);
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.get("enable_thinking"), Some(&serde_json::json!(false)));
    }

    #[test]
    fn parse_openai_response() {
        let body = r#"{"choices":[{"message":{"role":"assistant","content":" 你好 \n"}}],"usage":{"completion_tokens":42}}"#;
        let (content, tokens) = parse_response(body).unwrap();
        assert_eq!(content, "你好");
        assert_eq!(tokens, Some(42.0));
        assert!((tokens_per_second(tokens, 2000) - 21.0).abs() < 1e-9);
        assert!(parse_response("not json").is_err());
    }
}
