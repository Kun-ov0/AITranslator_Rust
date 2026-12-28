//! 关闭大模型思考模式（CoT）的请求体参数。
//!
//! 逻辑移植自参考项目 `MTool-Translator` 的 `build_no_think_fields`：
//! 翻译是直译任务，不需要思维链。不同厂商的参数名不统一，按「模型名优先、
//! Base URL 兜底」匹配；匹配不到厂商时返回空表，避免给未知服务端塞它不认识的字段。

use serde_json::{Map, Value, json};

/// Base URL 归一化：去掉末尾 `/` 以及误填的 `/chat/completions`、`/completions` 后缀。
pub fn normalize_base_url(input: &str) -> String {
    let mut s = input.trim().trim_end_matches('/').to_string();
    let lower = s.to_lowercase();
    for suffix in ["/chat/completions", "/completions"] {
        if lower.ends_with(suffix) {
            let keep = s.len() - suffix.len();
            s.truncate(keep);
            while s.ends_with('/') {
                s.pop();
            }
            break;
        }
    }
    s
}

/// 按厂商生成关闭思考模式的请求体字段。
pub fn no_think_fields(model: &str, base_url: &str) -> Map<String, Value> {
    let model = model.trim().to_lowercase();
    let base = normalize_base_url(base_url).to_lowercase();
    let mut fields = Map::new();

    // DeepSeek 官方 reasoner / R1 系列是强制思考模型，参数关不掉，只能换模型名。
    if (model.contains("deepseek") || base.contains("deepseek"))
        && (model.contains("reasoner") || model.ends_with("-r1") || model.contains("-r1-"))
    {
        return fields;
    }

    // 智谱 GLM-4.5 及以上（含 GLM-5 / 4.6 / 4.7）。
    let is_glm = model.contains("glm-")
        || model.starts_with("glm")
        || base.contains("bigmodel.cn")
        || base.contains("z.ai");
    if is_glm {
        fields.insert("thinking".into(), json!({ "type": "disabled" }));
    }

    // 千问 Qwen3 及以上（阿里云百炼 / 魔搭 / 硅基流动等）。
    let is_qwen = model.contains("qwen")
        || base.contains("dashscope")
        || base.contains("bailian")
        || base.contains("modelscope");
    if is_qwen {
        fields.insert("enable_thinking".into(), Value::Bool(false));
    }

    // Kimi（月之暗面 K2 系列）。
    if model.contains("kimi") || base.contains("moonshot") {
        fields.insert("enable_thinking".into(), Value::Bool(false));
    }

    // MiniMax / 稀宇。
    if model.contains("minimax") || model.contains("minimaxi") {
        fields.insert("thinking".into(), json!({ "type": "disabled" }));
    }

    // DeepSeek V4 默认开启思考（effort=high），官方域名和中转站都主动关闭。
    if (model.contains("deepseek") || base.contains("deepseek")) && !fields.contains_key("thinking") {
        fields.insert("thinking".into(), json!({ "type": "disabled" }));
    }

    // vLLM / SGLang 本地自建部署（Qwen3 等）：chat_template_kwargs 硬开关。
    if is_qwen
        && (base.contains("localhost")
            || base.contains("127.0.0.1")
            || base.contains(":8000"))
    {
        fields.insert(
            "chat_template_kwargs".into(),
            json!({ "enable_thinking": false }),
        );
    }

    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_base_url() {
        assert_eq!(
            normalize_base_url("https://api.x.com/v3/chat/completions/"),
            "https://api.x.com/v3"
        );
        assert_eq!(normalize_base_url("https://api.x.com/v1"), "https://api.x.com/v1");
    }

    #[test]
    fn glm_uses_thinking_disabled() {
        let f = no_think_fields("glm-4.7", "https://open.bigmodel.cn/api/paas/v4");
        assert_eq!(f.get("thinking"), Some(&json!({ "type": "disabled" })));
        assert!(!f.contains_key("enable_thinking"));
    }

    #[test]
    fn qwen_official_uses_enable_thinking_false() {
        let f = no_think_fields("qwen3.5-plus", "https://dashscope.aliyuncs.com/compatible-mode/v1");
        assert_eq!(f.get("enable_thinking"), Some(&Value::Bool(false)));
        assert!(!f.contains_key("chat_template_kwargs"));
    }

    #[test]
    fn local_qwen_adds_chat_template_kwargs() {
        let f = no_think_fields("Qwen3-8B", "http://127.0.0.1:8000/v1");
        assert_eq!(f.get("enable_thinking"), Some(&Value::Bool(false)));
        assert_eq!(
            f.get("chat_template_kwargs"),
            Some(&json!({ "enable_thinking": false }))
        );
    }

    #[test]
    fn deepseek_v4_disables_thinking_but_reasoner_is_skipped() {
        let f = no_think_fields("deepseek-v4-flash", "https://api.deepseek.com/v1");
        assert_eq!(f.get("thinking"), Some(&json!({ "type": "disabled" })));
        assert!(no_think_fields("deepseek-reasoner", "https://api.deepseek.com/v1").is_empty());
        assert!(no_think_fields("deepseek-r1-distill", "https://api.deepseek.com/v1").is_empty());
    }

    #[test]
    fn unknown_vendor_gets_no_extra_fields() {
        assert!(no_think_fields("my-custom-model", "https://example.com/v1").is_empty());
    }
}
