//! 换行符清理与回插（对应旧版 `LineBreakOperator`）。
//!
//! 旧实现以 C# `string` 的 UTF-16 码元长度计算相对位置，这里保持一致：所有位置计算都在
//! UTF-16 码元序列上进行，避免代理对（emoji / 生僻字）造成的偏移差异。

/// 每一项是（转义符，原文本中的相对位置 0..1 列表），按传入顺序排列。
pub type NewlinePositions = Vec<(String, Vec<f64>)>;

/// 默认要处理的转义符，顺序与旧版 `escapeChars` 一致。
pub const DEFAULT_ESCAPES: [&str; 3] = ["\r\n", "\n", "\t"];

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// 去掉 `escape_chars` 中的转义符，并记录每个转义符在原文本中的相对位置。
pub fn calculate_newline_positions(
    text: &str,
    escape_chars: &[&str],
) -> (NewlinePositions, String) {
    let mut result: NewlinePositions = Vec::with_capacity(escape_chars.len());
    let mut current: String = text.to_string();

    for escape in escape_chars {
        let total = utf16(&current).len();
        let mut positions = Vec::new();
        if total > 0 && !escape.is_empty() {
            let mut consumed = 0usize;
            let parts: Vec<&str> = current.split(escape).collect();
            for part in &parts[..parts.len().saturating_sub(1)] {
                consumed += utf16(part).len();
                positions.push(consumed as f64 / total as f64);
            }
            // C# 中 Split 后按 part.Length 累加，不含转义符本身
        }
        result.push(((*escape).to_string(), positions));
        if !escape.is_empty() {
            current = current.replace(escape, "");
        }
    }

    (result, current)
}

fn is_punct_after(c: u16) -> bool {
    const AFTER: &str = "・．，。！？；：”’）】》,!?;:\"')]}>…♡~#$%^&*@";
    AFTER.encode_utf16().any(|x| x == c)
}

fn is_punct_before(c: u16) -> bool {
    const BEFORE: &str = "“‘（【《([{<";
    BEFORE.encode_utf16().any(|x| x == c)
}

/// 按相对位置把转义符插回译文（含标点微调，句均长 ≥ 4 时窗口为 ±3）。
pub fn insert_newlines(translated: &str, positions: &NewlinePositions) -> String {
    let mut text_units: Vec<u16> = utf16(translated);

    for (escape, pos_list) in positions.iter().rev() {
        let length = text_units.len();
        if pos_list.is_empty() || length == 0 {
            continue;
        }
        let escape_units = utf16(escape);
        let mut out: Vec<u16> = Vec::with_capacity(length + escape_units.len() * pos_list.len());
        let mut last_pos: usize = 0;
        let average_sentence_length = length as f64 / (pos_list.len() + 1) as f64;

        for pos in pos_list {
            let mut current_pos = (*pos * length as f64) as isize;
            if average_sentence_length >= 4.0 {
                let mut punctuation_pos: Option<usize> = None;
                let fwd_end = (current_pos + 3).min(length as isize);
                let mut i = current_pos;
                while i < fwd_end {
                    if i >= 0 {
                        let c = text_units[i as usize];
                        if is_punct_after(c) {
                            punctuation_pos = Some(i as usize + 1);
                            break;
                        } else if is_punct_before(c) {
                            punctuation_pos = Some(i as usize);
                            break;
                        }
                    }
                    i += 1;
                }
                if punctuation_pos.is_none() {
                    let lower = (current_pos - 4).max(-1);
                    let mut i = current_pos - 1;
                    while i > lower {
                        if i >= 0 && (i as usize) < length {
                            let c = text_units[i as usize];
                            if is_punct_after(c) {
                                punctuation_pos = Some(i as usize + 1);
                                break;
                            } else if is_punct_before(c) {
                                punctuation_pos = Some(i as usize);
                                break;
                            }
                        }
                        i -= 1;
                    }
                }
                if let Some(p) = punctuation_pos {
                    current_pos = p as isize;
                }
            }
            let current_pos = (current_pos.max(last_pos as isize).min(length as isize)) as usize;
            out.extend_from_slice(&text_units[last_pos..current_pos]);
            out.extend_from_slice(&escape_units);
            last_pos = current_pos;
        }
        out.extend_from_slice(&text_units[last_pos..]);
        text_units = out;
    }

    String::from_utf16_lossy(&text_units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_escapes_returns_same_text() {
        let (pos, text) = calculate_newline_positions("こんにちは", &DEFAULT_ESCAPES);
        assert_eq!(text, "こんにちは");
        assert!(pos.iter().all(|(_, p)| p.is_empty()));
        assert_eq!(insert_newlines("你好", &pos), "你好");
    }

    #[test]
    fn newline_roundtrip_simple() {
        let src = "こんにちは\n世界";
        let (pos, cleaned) = calculate_newline_positions(src, &DEFAULT_ESCAPES);
        assert_eq!(cleaned, "こんにちは世界");
        // 5 / 8 = 0.625
        assert!((pos[1].1[0] - 0.625).abs() < 1e-9);
        // 译文每句 2 个字，句均长 < 4，不做标点微调：int(0.625 * 5) = 3
        let out = insert_newlines("你好世界啊", &pos);
        assert_eq!(out, "你好世\n界啊");
    }

    #[test]
    fn crlf_and_tab_roundtrip() {
        let src = "a\r\nb\tc";
        let (pos, cleaned) = calculate_newline_positions(src, &DEFAULT_ESCAPES);
        assert_eq!(cleaned, "abc");
        // "\r\n"：原串长度 6，前缀 "a" 长度 1 → 1/6；其余转义符无命中
        assert_eq!(pos[0].1.len(), 1);
        assert!((pos[0].1[0] - 1.0 / 6.0).abs() < 1e-9);
        // "\t"：去掉 \r\n 后为 "ab\tc"（长度 4），前缀 "ab" → 0.5
        assert_eq!(pos[2].1.len(), 1);
        assert!((pos[2].1[0] - 0.5).abs() < 1e-9);
        // 回插顺序：先 \t（长度 3 的译文，位置 1 → "甲\t乙丙"），再 \r\n（长度 4 的串，位置 int(4/6)=0 → 头插）
        let out = insert_newlines("甲乙丙", &pos);
        assert_eq!(out, "\r\n甲\t乙丙");
    }

    #[test]
    fn punctuation_adjusts_break_position() {
        // 原文 4 句 → 3 个 \n；译文句子够长时，断点会向最近的标点靠拢
        let src = "あいう\nえおか\nきくけ\nこさし";
        let (pos, _) = calculate_newline_positions(src, &DEFAULT_ESCAPES);
        let translated = "第一句话，第二句话。第三句话！第四句话？";
        let out = insert_newlines(translated, &pos);
        assert_eq!(out.matches('\n').count(), 3);
        // 断点应落在标点之后
        for line in out.split('\n').take(3) {
            let last = line.chars().last().unwrap();
            assert!("，。！？".contains(last), "断点应落在标点后: {line}");
        }
    }
}
