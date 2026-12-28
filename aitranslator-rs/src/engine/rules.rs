//! 清理规则 / 校验规则的 Rust 内置实现。
//!
//! 旧版通过 C# 脚本（Roslyn）执行 `.csx`。移植后内置了与原脚本语义一致的规则：
//! - 清理：`不清理` / `默认(日)` / `默认(英)` / `游戏(日)` / `游戏(英)`（黑名单从 `.csx` 文件自身解析）
//! - 校验：`不校验` / `文本` / `字幕` / `游戏(日)` / `游戏(英)`
//!
//! 构建时根据脚本内容特征识别，识别不了的脚本报错并提示可选规则。

use std::collections::HashSet;
use std::path::Path;

use regex::Regex;

// ───────────────────────────── 清理规则 ─────────────────────────────

const JA_BASE_PATTERNS: &[&str] = &[
    r"^\d+$",
    r"^[a-zA-Z]+$",
    r"^[\d,]+$",
    r"^[a-zA-Z,._]+$",
    r"^[a-zA-Z0-9,._; ]+$",
    r"^[\d+\-*/a-zA-Z ]+$",
    r"^[+\-*/=]+$",
    r"^[a-zA-Z+\-*/ ]+$",
    r"^[a-zA-Z+\-*/,._; ]+$",
    r"^[,.;_*+/=]+$",
    r"^[a-zA-Z0-9\\,.;_*+/=]+$",
    r"^[a-zA-Z ]+$",
    r"^[a-zA-Z +*/]+$",
    r"^[a-zA-Z ,.;_*+/=]+$",
    r"^[\u{4e00}-\u{9fff}]+$",
];

const JA_HAS_KANA_PATTERN: &str =
    r"[\u{3040}-\u{3096}\u{30A0}-\u{30FF}\u{4E00}-\u{9FFF}\u{31F0}-\u{31FF}]+";

const EN_DEFAULT_PATTERNS: &[&str] = &[r"^\d+$", r"^[\d,]+$", r"^[+\-*/=]+$", r"^[,.;_*+/=]+$"];

#[derive(Debug)]
pub struct CleanRule {
    patterns: Vec<Regex>,
    /// 放在最后、`reverse=false` 的正则：必须命中才保留（日文「含假名/汉字」检查）。
    require_pattern: Option<Regex>,
    blacklist: Option<HashSet<String>>,
}

impl CleanRule {
    pub fn keep_all() -> Self {
        Self {
            patterns: Vec::new(),
            require_pattern: None,
            blacklist: None,
        }
    }

    fn build_regex(patterns: &[&str], require_pattern: Option<&str>) -> Self {
        let compiled = patterns
            .iter()
            .map(|p| Regex::new(p).expect("内置清理正则必须合法"))
            .collect();
        let require = require_pattern.map(|p| Regex::new(p).expect("内置清理正则必须合法"));
        Self {
            patterns: compiled,
            require_pattern: require,
            blacklist: None,
        }
    }

    /// 默认清理规则。
    pub fn default_for(japanese: bool) -> Self {
        if japanese {
            Self::build_regex(JA_BASE_PATTERNS, Some(JA_HAS_KANA_PATTERN))
        } else {
            Self::build_regex(EN_DEFAULT_PATTERNS, None)
        }
    }

    /// 游戏清理规则：默认规则 + `.csx` 内嵌的精确黑名单。
    pub fn game(japanese: bool, blacklist: HashSet<String>) -> Self {
        let mut rule = Self::default_for(japanese);
        rule.blacklist = if blacklist.is_empty() {
            None
        } else {
            Some(blacklist)
        };
        rule
    }

    pub fn is_noop(&self) -> bool {
        self.patterns.is_empty() && self.require_pattern.is_none() && self.blacklist.is_none()
    }

    /// 该条文本是否保留。
    pub fn keep(&self, text: &str) -> bool {
        if let Some(bl) = &self.blacklist {
            if bl.contains(text) {
                return false;
            }
        }
        for re in &self.patterns {
            if re.is_match(text) {
                return false;
            }
        }
        if let Some(req) = &self.require_pattern {
            if !req.is_match(text) {
                return false;
            }
        }
        true
    }

    pub fn filter<'a>(&self, items: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        if self.is_noop() {
            return items.into_iter().collect();
        }
        items.into_iter().filter(|s| self.keep(s)).collect()
    }
}

/// 从游戏清理脚本里提取 `{"文本",null},` 形式的黑名单。
pub fn parse_game_blacklist(script: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    let Some(start) = script.find("clearDics") else {
        return set;
    };
    let rest = &script[start..];
    let Some(open) = rest.find('{') else {
        return set;
    };
    let body = &rest[open + 1..];
    // 字典体以单独一行的 `};` 结束
    let end = body.find("\n};").unwrap_or(body.len());
    let body = &body[..end];

    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // 找到条目开头的 `{` 后紧跟可选的空白与 `"`
        if bytes[i] == b'{' {
            let mut j = i + 1;
            while j < bytes.len()
                && (bytes[j] == b' ' || bytes[j] == b'\t' || bytes[j] == b'\n' || bytes[j] == b'\r')
            {
                j += 1;
            }
            // 跳过 @" 或 " 字面量
            let verbatim = bytes.get(j) == Some(&b'@');
            if verbatim {
                j += 1;
            }
            if bytes.get(j) == Some(&b'"') {
                j += 1;
                let (lit, next) = read_cs_string(&body[j..], verbatim);
                let end = j + next;
                // 字面量之后应是 `,null}` 或 `, null }` 之类
                let after = body[end..].trim_start();
                if after.starts_with(",null") || after.starts_with(", null") {
                    set.insert(lit);
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    set
}

/// 读取 C# 字符串字面量（位于起始引号之后），返回 (解码后的内容, 结束引号后的偏移)。
fn read_cs_string(s: &str, verbatim: bool) -> (String, usize) {
    let mut out = String::new();
    let mut chars = s.char_indices().peekable();
    while let Some((idx, c)) = chars.next() {
        if verbatim {
            if c == '"' {
                if s[idx + 1..].starts_with('"') {
                    chars.next();
                    out.push('"');
                    continue;
                }
                return (out, idx + 1);
            }
            out.push(c);
            continue;
        }
        match c {
            '"' => return (out, idx + 1),
            '\\' => {
                let Some((_, esc)) = chars.next() else { break };
                match esc {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '0' => out.push('\0'),
                    '\\' => out.push('\\'),
                    '"' => out.push('"'),
                    '\'' => out.push('\''),
                    'u' => {
                        let mut hex = String::new();
                        for _ in 0..4 {
                            if let Some((_, h)) = chars.next() {
                                hex.push(h);
                            }
                        }
                        if let Ok(code) = u32::from_str_radix(&hex, 16) {
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
                        }
                    }
                    other => out.push(other),
                }
            }
            other => out.push(other),
        }
    }
    (out, s.len())
}

/// 根据 `.csx` 文件内容构建清理规则。
pub fn build_clean_rule(script: &str, dic_name: &str) -> Result<CleanRule, String> {
    let japanese = dic_name.contains("日文") || script.contains("\\u3040");
    if script.contains("return Strs;") {
        return Ok(CleanRule::keep_all());
    }
    if script.contains("clearDics") {
        let blacklist = parse_game_blacklist(script);
        return Ok(CleanRule::game(japanese, blacklist));
    }
    if script.contains("regexes") {
        return Ok(CleanRule::default_for(japanese));
    }
    Err("无法识别的清理规则脚本，目前内置支持：不清理 / 默认 / 游戏".into())
}

pub fn load_clean_rule(path: &Path, dic_name: &str) -> Result<CleanRule, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("清理规则文件读取失败：{e}"))?;
    build_clean_rule(&text, dic_name)
}

// ───────────────────────────── 校验规则 ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifyRule {
    None,
    /// 文本：译文长度 > 原文 + 100 视为退化
    Text,
    /// 字幕：空 / 与原文本相同 / 长度 > 原文 + 50
    Subtitle,
    /// 游戏：长度 > 原文 + 30；日文方向额外检查残留日文；相似度 > 90
    Game {
        check_japanese: bool,
    },
}

/// C# `string.Length` 的语义：UTF-16 码元个数。
#[inline]
pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn levenshtein_utf16(a: &[u16], b: &[u16]) -> usize {
    let (str1, str2) = if a.len() < b.len() { (b, a) } else { (a, b) };
    if str2.is_empty() {
        return str1.len();
    }
    let mut previous: Vec<usize> = (0..=str2.len()).collect();
    let mut current = vec![0usize; str2.len() + 1];
    for (i, ca) in str1.iter().enumerate() {
        current[0] = i + 1;
        for (j, cb) in str2.iter().enumerate() {
            let insertions = previous[j + 1] + 1;
            let deletions = current[j] + 1;
            let substitutions = previous[j] + usize::from(ca != cb);
            current[j + 1] = insertions.min(deletions).min(substitutions);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[str2.len()]
}

/// 与旧脚本 `CalculateSimilarity` 一致，返回 0–100 的百分比。
pub fn similarity(source: &str, translated: &str) -> f64 {
    let a: Vec<u16> = source.encode_utf16().collect();
    let b: Vec<u16> = translated.encode_utf16().collect();
    let max_len = a.len().max(b.len());
    if max_len == 0 {
        return 100.0;
    }
    let distance = levenshtein_utf16(&a, &b);
    (1.0 - distance as f64 / max_len as f64) * 100.0
}

impl VerifyRule {
    /// 通过返回 `Ok(())`，否则 `Err(错误文案)`（与旧脚本提示语完全一致）。
    pub fn verify(&self, source: &str, translated: &str) -> Result<(), String> {
        let src_len = utf16_len(source);
        let dst_len = utf16_len(translated);
        match self {
            VerifyRule::None => Ok(()),
            VerifyRule::Text => {
                if dst_len > src_len + 100 {
                    return Err("返回结果长度过长，怀疑模型退化".into());
                }
                Ok(())
            }
            VerifyRule::Subtitle => {
                if translated.is_empty() {
                    return Err("返回的翻译结果为空".into());
                }
                if translated == source {
                    return Err("返回的翻译结果和原文本一致".into());
                }
                if dst_len > src_len + 50 {
                    return Err("返回结果长度过长，怀疑模型退化".into());
                }
                Ok(())
            }
            VerifyRule::Game { check_japanese } => {
                if dst_len > src_len + 30 {
                    return Err("返回结果长度过长，怀疑模型退化".into());
                }
                if *check_japanese && contains_japanese(translated) {
                    return Err("翻译包含日文".into());
                }
                if similarity(source, translated) > 90.0 {
                    return Err("翻译相似度过高".into());
                }
                Ok(())
            }
        }
    }
}

/// 与 `游戏.csx` 的日文残留正则一致：`[\u3040-\u309F\u30A0-\u30FA\u30FD-\u30FF\uFF66-\uFF9F]+`。
pub fn contains_japanese(text: &str) -> bool {
    text.chars().any(|c| {
        let u = c as u32;
        (0x3040..=0x309F).contains(&u)
            || (0x30A0..=0x30FA).contains(&u)
            || (0x30FD..=0x30FF).contains(&u)
            || (0xFF66..=0xFF9F).contains(&u)
    })
}

/// 根据 `.csx` 文件内容识别校验规则。
pub fn build_verify_rule(script: &str) -> Result<VerifyRule, String> {
    if script.contains("japanesePattern") {
        return Ok(VerifyRule::Game {
            check_japanese: true,
        });
    }
    if script.contains("Untranslated.Length + 30") {
        return Ok(VerifyRule::Game {
            check_japanese: false,
        });
    }
    if script.contains("Untranslated.Length + 100") {
        return Ok(VerifyRule::Text);
    }
    if script.contains("Translated.Length == 0") {
        return Ok(VerifyRule::Subtitle);
    }
    if script.contains("return (true, string.Empty);") {
        return Ok(VerifyRule::None);
    }
    Err("无法识别的校验规则脚本，目前内置支持：不校验 / 文本 / 字幕 / 游戏".into())
}

pub fn load_verify_rule(path: &Path) -> Result<VerifyRule, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("校验规则文件读取失败：{e}"))?;
    build_verify_rule(&text)
}

// ───────────────────────────── 对话格式（本地模型用） ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptFormat {
    ChatMl,
    Gemma2,
}

/// 根据对话格式脚本名或内容选择内置编码器。
pub fn build_prompt_format(name: Option<&str>, script: Option<&str>) -> PromptFormat {
    let n = name.unwrap_or("").to_ascii_lowercase();
    if n.contains("gemma") {
        return PromptFormat::Gemma2;
    }
    if n.contains("chatml") {
        return PromptFormat::ChatMl;
    }
    if let Some(s) = script {
        if s.contains("<start_of_turn>") {
            return PromptFormat::Gemma2;
        }
    }
    PromptFormat::ChatMl
}

impl PromptFormat {
    fn role(fmt: PromptFormat, role: &str) -> String {
        match fmt {
            PromptFormat::ChatMl => role.to_ascii_lowercase(),
            PromptFormat::Gemma2 => {
                if role.eq_ignore_ascii_case("assistant") {
                    "model".into()
                } else {
                    role.to_ascii_lowercase()
                }
            }
        }
    }

    fn encode_header(&self, role: &str) -> String {
        match self {
            PromptFormat::ChatMl => format!("<|im_start|>{}\n", Self::role(*self, role)),
            PromptFormat::Gemma2 => format!("<start_of_turn>{}\n", Self::role(*self, role)),
        }
    }

    pub fn encode_message(&self, role: &str, content: &str) -> String {
        let end = match self {
            PromptFormat::ChatMl => "<|im_end|>\n",
            PromptFormat::Gemma2 => "<end_of_turn>\n",
        };
        format!("{}{}{}", self.encode_header(role), content, end)
    }

    /// 整段对话编码为提示词，尾部附带 assistant 起始标记。
    pub fn encode(&self, messages: &[(String, String)]) -> String {
        let mut s = String::new();
        if matches!(self, PromptFormat::Gemma2) {
            s.push_str("<bos>\n");
        }
        for (role, content) in messages {
            s.push_str(&self.encode_message(role, content));
        }
        s.push_str(&self.encode_header("assistant"));
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ja_keeps_japanese_text() {
        let rule = CleanRule::default_for(true);
        assert!(rule.keep("こんにちは世界"));
        assert!(rule.keep("桜の花"));
        // 原脚本「仅包含汉字」的条目会被清理，纯汉字不送翻
        assert!(!rule.keep("桜"));
        assert!(!rule.keep("12345"));
        assert!(!rule.keep("hello"));
        // 纯汉字被「仅包含汉字」正则清理；夹带假名的汉字串保留
        assert!(!rule.keep("漢字"));
        assert!(rule.keep("漢字だけ"));
        assert!(!rule.keep("hello world"));
        assert!(!rule.keep(""));
    }

    #[test]
    fn default_en_drops_numbers_only() {
        let rule = CleanRule::default_for(false);
        assert!(rule.keep("Hello world."));
        assert!(!rule.keep("123"));
        assert!(!rule.keep("12,345"));
        assert!(!rule.keep("*+/="));
    }

    #[test]
    fn verify_text_rule() {
        let rule = VerifyRule::Text;
        assert!(rule.verify("abc", "abcdef").is_ok());
        let long = "x".repeat(104);
        assert_eq!(
            rule.verify("abc", &long).unwrap_err(),
            "返回结果长度过长，怀疑模型退化"
        );
    }

    #[test]
    fn verify_subtitle_rule() {
        let rule = VerifyRule::Subtitle;
        assert_eq!(rule.verify("a", "").unwrap_err(), "返回的翻译结果为空");
        assert_eq!(
            rule.verify("同じ", "同じ").unwrap_err(),
            "返回的翻译结果和原文本一致"
        );
        assert!(rule.verify("hello", "你好").is_ok());
    }

    #[test]
    fn verify_game_rule() {
        let ja = VerifyRule::Game {
            check_japanese: true,
        };
        assert_eq!(
            ja.verify("こんにちは", "こんにちは！").unwrap_err(),
            "翻译包含日文"
        );
        assert_eq!(
            ja.verify("hello world", "hello world!").unwrap_err(),
            "翻译相似度过高"
        );
        assert!(ja.verify("こんにちは", "你好世界").is_ok());
        let en = VerifyRule::Game {
            check_japanese: false,
        };
        assert!(en.verify("こんにちは", "こんにちは世界").is_ok());
    }

    #[test]
    fn parse_blacklist_literals() {
        let script = r#"
Dictionary<string, object?> clearDics = new Dictionary<string, object?>()
{
      {"",null},
      {"'",null},
      {"say \"hi\"",null},
      {"line\nbreak",null},
};
"#;
        let bl = parse_game_blacklist(script);
        assert!(bl.contains(""));
        assert!(bl.contains("'"));
        assert!(bl.contains("say \"hi\""));
        assert!(bl.contains("line\nbreak"));
        assert!(!bl.contains("other"));
    }

    #[test]
    fn prompt_formats_encode() {
        let msgs = vec![
            ("system".to_string(), "sys".to_string()),
            ("user".to_string(), "hi".to_string()),
        ];
        assert_eq!(
            PromptFormat::ChatMl.encode(&msgs),
            "<|im_start|>system\nsys<|im_end|>\n<|im_start|>user\nhi<|im_end|>\n<|im_start|>assistant\n"
        );
        assert_eq!(
            PromptFormat::Gemma2.encode(&msgs),
            "<bos>\n<start_of_turn>system\nsys<end_of_turn>\n<start_of_turn>user\nhi<end_of_turn>\n<start_of_turn>model\n"
        );
    }
}
