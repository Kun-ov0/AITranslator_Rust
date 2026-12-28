//! 文件持久化：JSON（带 `_bak` 备份恢复）、SRT、TXT（多编码探测）、T++ CSV。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::core::error::{AppError, Result};

fn bak_path(path: &Path) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let name = if ext.is_empty() {
        format!("{stem}_bak")
    } else {
        format!("{stem}_bak.{ext}")
    };
    path.with_file_name(name)
}

/// 原子替换写入：先写 `_bak`，再覆盖目标。
fn write_with_bak(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bak = bak_path(path);
    std::fs::write(&bak, content)?;
    if path.exists() {
        // Windows 上 rename 不能覆盖已存在文件，先删再改名；失败再退回复制。
        if std::fs::remove_file(path).is_err() || std::fs::rename(&bak, path).is_err() {
            std::fs::copy(&bak, path)?;
            let _ = std::fs::remove_file(&bak);
        }
    } else {
        std::fs::rename(&bak, path)?;
    }
    Ok(())
}

fn read_with_bak<T>(path: &Path, parse: impl Fn(&str) -> Result<T>) -> Result<T> {
    let bak = bak_path(path);
    if bak.is_file() {
        if let Ok(text) = std::fs::read_to_string(&bak) {
            if let Ok(v) = parse(&text) {
                let _ = std::fs::rename(&bak, path);
                return Ok(v);
            }
        }
        let _ = std::fs::remove_file(&bak);
    }
    let text = std::fs::read_to_string(path)?;
    parse(&text)
}

fn strip_bom(s: &str) -> &str {
    s.strip_prefix('\u{feff}').unwrap_or(s)
}

// ───────────────────────────── JSON ─────────────────────────────

pub fn json_load<T: DeserializeOwned>(path: &Path) -> Result<T> {
    if !path.is_file() {
        return Err(AppError::known(format!("文件不存在：{}", path.display())));
    }
    read_with_bak(path, |text| Ok(serde_json::from_str(strip_bom(text))?))
}

/// 与旧版 `JsonSerializerSettings { DefaultValueHandling = Ignore }` 对齐：结构体字段全部写出，
/// 可选字段用 `skip_serializing_if` 控制；读取方（含旧版 C#）对多余字段不敏感。
pub fn json_save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let text = serde_json::to_string_pretty(value)?;
    write_with_bak(path, &text)
}

pub fn load_kv_json(path: &Path) -> Result<IndexMap<String, String>> {
    json_load::<IndexMap<String, String>>(path)
}

pub fn save_kv_json(path: &Path, map: &IndexMap<String, String>) -> Result<()> {
    json_save(path, map)
}

/// 文本翻译的进度/失败记录：`Dictionary<int,string>`，JSON 里键是字符串。
pub fn load_int_map_json(path: &Path) -> Result<BTreeMap<i64, String>> {
    let raw: IndexMap<String, String> = json_load(path)?;
    let mut out = BTreeMap::new();
    for (k, v) in raw {
        let idx: i64 = k
            .parse()
            .map_err(|_| AppError::known(format!("读取Json文件失败：无效的序号 {k}")))?;
        out.insert(idx, v);
    }
    Ok(out)
}

pub fn save_int_map_json(path: &Path, map: &BTreeMap<i64, String>) -> Result<()> {
    let raw: IndexMap<String, String> = map
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    json_save(path, &raw)
}

// ───────────────────────────── SRT ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SrtData {
    #[serde(rename = "Time")]
    pub time: String,
    #[serde(rename = "Text")]
    pub text: String,
}

impl SrtData {
    pub fn block(&self) -> String {
        format!("{}\n{}", self.time, self.text)
    }
}

fn parse_srt(text: &str) -> Result<BTreeMap<i32, SrtData>> {
    let normalized = strip_bom(text).replace("\r\n", "\n");
    let mut out = BTreeMap::new();
    for block in normalized.split("\n\n") {
        if block.trim().is_empty() {
            continue;
        }
        let lines: Vec<&str> = block.split('\n').filter(|l| !l.trim().is_empty()).collect();
        if lines.len() < 2 {
            return Err(AppError::known("Srt文件格式错误:格式错误"));
        }
        let index: i32 = lines[0]
            .trim()
            .parse()
            .map_err(|_| AppError::known("Srt文件格式错误:格式错误"))?;
        let time = lines[1].trim_matches('\r').to_string();
        let text = lines[2..]
            .iter()
            .map(|l| l.trim_matches('\r'))
            .collect::<Vec<_>>()
            .join("\n");
        out.insert(index, SrtData { time, text });
    }
    Ok(out)
}

pub fn load_srt(path: &Path) -> Result<BTreeMap<i32, SrtData>> {
    if !path.is_file() {
        return Err(AppError::known(format!(
            "不存在原始文件 {}",
            path.display()
        )));
    }
    read_with_bak(path, parse_srt)
}

pub fn save_srt(data: &BTreeMap<i32, SrtData>, path: &Path) -> Result<()> {
    let mut s = String::new();
    for (idx, item) in data {
        s.push_str(&format!("{idx}\n{}\n\n", item.block()));
    }
    write_with_bak(path, &s)
}

// ───────────────────────────── TXT ─────────────────────────────

fn decode_text(bytes: &[u8], path: &Path) -> Result<String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok(s.to_string());
    }
    for enc in [encoding_rs::SHIFT_JIS, encoding_rs::GBK, encoding_rs::BIG5] {
        if let Some(decoded) = enc.decode_without_bom_handling_and_without_replacement(bytes) {
            return Ok(decoded.into_owned());
        }
    }
    Err(AppError::known(format!(
        "解码失败:{}，目前仅支持以下编码:UTF8/shift_jis/gbk/big5",
        path.display()
    )))
}

fn parse_txt(text: &str) -> Result<Vec<String>> {
    Ok(text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect())
}

pub fn load_txt(path: &Path) -> Result<Vec<String>> {
    if !path.is_file() {
        return Err(AppError::known(format!(
            "不存在原始文件 {}",
            path.display()
        )));
    }
    let bytes = std::fs::read(path)?;
    let decoded = decode_text(&bytes, path)?;
    parse_txt(&decoded)
}

pub fn save_txt(lines: &[String], path: &Path) -> Result<()> {
    write_with_bak(path, &lines.join("\n"))
}

// ───────────────────────────── T++ CSV 文件夹 ─────────────────────────────

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = strip_bom(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                other => field.push(other),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.into_iter()
        .filter(|r| !(r.len() == 1 && r[0].is_empty()))
        .collect()
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn load_kv_csv(path: &Path) -> Result<IndexMap<String, String>> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8(bytes)
        .map_err(|e| AppError::known(format!("读取文件失败：{}（{e}）", path.display())))?;
    let mut out = IndexMap::new();
    for row in parse_csv(&text) {
        let key = row.first().cloned().unwrap_or_default();
        let val = row.get(1).cloned().unwrap_or_default();
        if out.contains_key(&key) {
            return Err(AppError::known(format!("CSV 中存在重复的键：{key}")));
        }
        out.insert(key, val);
    }
    Ok(out)
}

pub fn save_kv_csv(items: &[(String, String)], path: &Path) -> Result<()> {
    let mut s = String::new();
    for (k, v) in items {
        s.push_str(&csv_escape(k));
        s.push(',');
        s.push_str(&csv_escape(v));
        s.push_str("\r\n");
    }
    write_with_bak(path, &s)
}

/// T++ 原始数据：文件夹下（递归）所有 csv，键为相对路径，值为该文件的键值表。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CsvFolder {
    pub files: IndexMap<String, IndexMap<String, String>>,
}

impl CsvFolder {
    pub fn total_count(&self) -> usize {
        self.files.values().map(|m| m.len()).sum()
    }
}

fn collect_csv(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_csv(&p, base, out);
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("csv"))
            .unwrap_or(false)
        {
            let rel = p
                .strip_prefix(base)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, p));
        }
    }
}

pub fn load_csv_folder(dir: &Path) -> Result<CsvFolder> {
    let mut files = IndexMap::new();
    let mut found = Vec::new();
    collect_csv(dir, dir, &mut found);
    for (rel, path) in found {
        let map = load_kv_csv(&path)?;
        let map: IndexMap<String, String> = map
            .into_iter()
            .filter(|(k, _)| !k.trim().is_empty())
            .collect();
        if !map.is_empty() {
            files.insert(rel, map);
        }
    }
    Ok(CsvFolder { files })
}

pub fn save_csv_folder(dir: &Path, folder: &CsvFolder) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (rel, map) in &folder.files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let items: Vec<(String, String)> =
            map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        save_kv_csv(&items, &path)?;
    }
    Ok(())
}

/// 把 `文件||原文` 形式的扁平字典拆回按文件分组的结构。
pub fn unflatten_tpp(flat: &IndexMap<String, String>) -> CsvFolder {
    let mut files: IndexMap<String, IndexMap<String, String>> = IndexMap::new();
    for (key, value) in flat {
        let (file, text) = match key.split_once("||") {
            Some((f, rest)) => (f.to_string(), rest.to_string()),
            None => (key.clone(), String::new()),
        };
        files.entry(file).or_default().insert(text, value.clone());
    }
    CsvFolder { files }
}

/// 把按文件分组的结构拍平成 `文件||原文` 的有序表。
pub fn flatten_tpp(folder: &CsvFolder) -> IndexMap<String, String> {
    let mut out = IndexMap::new();
    for (file, map) in &folder.files {
        for (text, translated) in map {
            out.insert(format!("{file}||{text}"), translated.clone());
        }
    }
    out
}
