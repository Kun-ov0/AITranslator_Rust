//! 四类翻译数据（MTool JSON / T++ CSV 文件夹 / SRT / TXT）。
//!
//! 文件名与旧版 `PublicParams.GetFileName` 完全一致，保证旧任务目录可以直接续翻。

use std::collections::BTreeMap;
use std::path::Path;

use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use unicode_normalization::UnicodeNormalization;

use crate::core::config::TranslateDataType;
use crate::core::error::{AppError, Result};
use crate::core::paths::{self, GenFile};
use crate::engine::persist::{self, CsvFolder, SrtData as SrtItem};
use crate::engine::rules::CleanRule;

fn nfkc(s: &str) -> String {
    s.nfkc().collect()
}

/// T++ 按文件分组的数据结构，JSON 形态与旧版 `Dictionary<string, Dictionary<string,string?>>` 一致。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TppFolder(pub IndexMap<String, IndexMap<String, String>>);

impl Serialize for TppFolder {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for TppFolder {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        // 值为 null 的条目按空串处理（旧版 Dictionary<string,string?>）
        let raw = IndexMap::<String, IndexMap<String, Option<String>>>::deserialize(deserializer)?;
        Ok(TppFolder(
            raw.into_iter()
                .map(|(f, m)| {
                    (
                        f,
                        m.into_iter()
                            .map(|(k, v)| (k, v.unwrap_or_default()))
                            .collect(),
                    )
                })
                .collect(),
        ))
    }
}

fn total(folder: &TppFolder) -> usize {
    folder.0.values().map(|m| m.len()).sum()
}

fn load_tpp_folder(path: &Path) -> Result<TppFolder> {
    persist::json_load(path)
}

fn flat_from_folder(folder: TppFolder) -> IndexMap<String, String> {
    let mut out = IndexMap::new();
    for (file, map) in folder.0 {
        for (k, v) in map {
            out.insert(format!("{file}||{k}"), v);
        }
    }
    out
}

fn folder_from_flat(flat: &IndexMap<String, String>) -> TppFolder {
    let mut files: IndexMap<String, IndexMap<String, String>> = IndexMap::new();
    for (key, value) in flat {
        let (file, text) = match key.split_once("||") {
            Some((f, rest)) => (f.to_string(), rest.to_string()),
            None => (key.clone(), String::new()),
        };
        files.entry(file).or_default().insert(text, value.clone());
    }
    TppFolder(files)
}

// ───────────────────────────── KV（MTool） ─────────────────────────────

#[derive(Clone, Debug)]
pub struct KvData {
    pub dic_name: String,
    pub source: IndexMap<String, String>,
    pub cleaned: Option<IndexMap<String, String>>,
    pub successful: IndexMap<String, String>,
    pub failed: IndexMap<String, String>,
    pub untranslated: IndexMap<String, String>,
}

impl KvData {
    pub fn load(dic_name: &str) -> Result<Self> {
        let source_path = paths::task_file(dic_name, TranslateDataType::Kv, GenFile::Source);
        if !source_path.is_file() {
            return Err(AppError::known("不存在原始文件"));
        }
        let source = persist::load_kv_json(&source_path)?;
        let cleaned_path = paths::task_file(dic_name, TranslateDataType::Kv, GenFile::Cleaned);
        let cleaned = if cleaned_path.is_file() {
            Some(persist::load_kv_json(&cleaned_path)?)
        } else {
            None
        };
        let successful_path =
            paths::task_file(dic_name, TranslateDataType::Kv, GenFile::Successful);
        let successful = if successful_path.is_file() {
            persist::load_kv_json(&successful_path)?
        } else {
            IndexMap::new()
        };
        let failed_path = paths::task_file(dic_name, TranslateDataType::Kv, GenFile::Failed);
        let failed = if failed_path.is_file() {
            persist::load_kv_json(&failed_path)?
        } else {
            IndexMap::new()
        };
        Ok(Self {
            dic_name: dic_name.to_string(),
            source,
            cleaned,
            successful,
            failed,
            untranslated: IndexMap::new(),
        })
    }

    pub fn reload(&mut self) -> Result<()> {
        *self = Self::load(&self.dic_name)?;
        Ok(())
    }

    pub fn is_cleaned(&self) -> bool {
        self.cleaned.is_some()
    }

    pub fn clear(&mut self, rule: &CleanRule, cancelled: &dyn Fn() -> bool) -> Result<()> {
        let mut out = IndexMap::new();
        for (k, v) in &self.source {
            if cancelled() {
                return Err(AppError::known("按下暂停按钮"));
            }
            if rule.keep(k) {
                out.insert(k.clone(), nfkc(v));
            }
        }
        persist::save_kv_json(
            &paths::task_file(&self.dic_name, TranslateDataType::Kv, GenFile::Cleaned),
            &out,
        )?;
        self.reload()
    }

    pub fn get_untranslated(&mut self) {
        self.untranslated.clear();
        let Some(cleaned) = &self.cleaned else { return };
        for (k, v) in cleaned {
            if self.successful.contains_key(k) || self.failed.contains_key(k) {
                continue;
            }
            self.untranslated.insert(k.clone(), v.clone());
        }
    }

    pub fn progress(&self) -> f64 {
        let Some(cleaned) = &self.cleaned else {
            return 0.0;
        };
        if cleaned.is_empty() {
            return 100.0;
        }
        (self.successful.len() + self.failed.len()) as f64 / cleaned.len() as f64 * 100.0
    }

    pub fn failed_count(&self) -> usize {
        self.failed.len()
    }

    pub fn clear_failed(&mut self) {
        self.failed.clear();
    }

    pub fn save_successful(&self) -> Result<()> {
        persist::save_kv_json(
            &paths::task_file(&self.dic_name, TranslateDataType::Kv, GenFile::Successful),
            &self.successful,
        )
    }

    pub fn save_failed(&self) -> Result<()> {
        persist::save_kv_json(
            &paths::task_file(&self.dic_name, TranslateDataType::Kv, GenFile::Failed),
            &self.failed,
        )
    }

    pub fn merge(&mut self, file_name: &str) -> Result<()> {
        self.reload()?;
        let mut out = IndexMap::new();
        for key in self.source.keys() {
            if let Some(v) = self.successful.get(key) {
                out.insert(key.clone(), v.clone());
            } else if let Some(v) = self.failed.get(key) {
                out.insert(key.clone(), v.clone());
            }
        }
        persist::save_kv_json(&paths::merged_file(&self.dic_name, file_name), &out)
    }

    pub fn history(&self, count: usize) -> Vec<(String, String)> {
        if count == 0 {
            return Vec::new();
        }
        let start = self.successful.len().saturating_sub(count);
        self.successful
            .iter()
            .skip(start)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
}

// ───────────────────────────── T++ ─────────────────────────────

#[derive(Clone, Debug)]
pub struct TppData {
    pub dic_name: String,
    pub source: IndexMap<String, String>,
    pub cleaned: Option<IndexMap<String, String>>,
    pub successful: IndexMap<String, String>,
    pub failed: IndexMap<String, String>,
    pub untranslated: IndexMap<String, String>,
}

impl TppData {
    pub fn load(dic_name: &str) -> Result<Self> {
        let source_dir = paths::task_file(dic_name, TranslateDataType::Tpp, GenFile::Source);
        if !source_dir.is_dir() {
            return Err(AppError::known("不存在原始文件"));
        }
        let source = flat_from_folder(TppFolder(persist::load_csv_folder(&source_dir)?.files));
        let cleaned_path = paths::task_file(dic_name, TranslateDataType::Tpp, GenFile::Cleaned);
        let cleaned = if cleaned_path.is_file() {
            Some(flat_from_folder(load_tpp_folder(&cleaned_path)?))
        } else {
            None
        };
        let successful_path =
            paths::task_file(dic_name, TranslateDataType::Tpp, GenFile::Successful);
        let successful = if successful_path.is_file() {
            flat_from_folder(load_tpp_folder(&successful_path)?)
        } else {
            IndexMap::new()
        };
        let failed_path = paths::task_file(dic_name, TranslateDataType::Tpp, GenFile::Failed);
        let failed = if failed_path.is_file() {
            flat_from_folder(load_tpp_folder(&failed_path)?)
        } else {
            IndexMap::new()
        };
        Ok(Self {
            dic_name: dic_name.to_string(),
            source,
            cleaned,
            successful,
            failed,
            untranslated: IndexMap::new(),
        })
    }

    pub fn reload(&mut self) -> Result<()> {
        *self = Self::load(&self.dic_name)?;
        Ok(())
    }

    pub fn is_cleaned(&self) -> bool {
        self.cleaned.is_some()
    }

    pub fn clear(&mut self, rule: &CleanRule, cancelled: &dyn Fn() -> bool) -> Result<()> {
        let source_dir = paths::task_file(&self.dic_name, TranslateDataType::Tpp, GenFile::Source);
        let folder = persist::load_csv_folder(&source_dir)?;
        let folder = TppFolder(folder.files);
        let mut out = TppFolder(IndexMap::new());
        for (file, map) in &folder.0 {
            for key in map.keys() {
                if cancelled() {
                    return Err(AppError::known("按下暂停按钮"));
                }
                if rule.keep(key) {
                    let n = nfkc(key);
                    out.0.entry(file.clone()).or_default().insert(n.clone(), n);
                }
            }
        }
        persist::json_save(
            &paths::task_file(&self.dic_name, TranslateDataType::Tpp, GenFile::Cleaned),
            &out,
        )?;
        self.reload()
    }

    pub fn get_untranslated(&mut self) {
        self.untranslated.clear();
        let Some(cleaned) = &self.cleaned else { return };
        for (k, v) in cleaned {
            if self.successful.contains_key(k) || self.failed.contains_key(k) {
                continue;
            }
            self.untranslated.insert(k.clone(), v.clone());
        }
    }

    pub fn progress(&self) -> f64 {
        let Some(cleaned) = &self.cleaned else {
            return 0.0;
        };
        if cleaned.is_empty() {
            return 100.0;
        }
        (self.successful.len() + self.failed.len()) as f64 / cleaned.len() as f64 * 100.0
    }

    pub fn failed_count(&self) -> usize {
        self.failed.len()
    }

    pub fn clear_failed(&mut self) {
        self.failed.clear();
    }

    pub fn save_successful(&self) -> Result<()> {
        persist::json_save(
            &paths::task_file(&self.dic_name, TranslateDataType::Tpp, GenFile::Successful),
            &folder_from_flat(&self.successful),
        )
    }

    pub fn save_failed(&self) -> Result<()> {
        persist::json_save(
            &paths::task_file(&self.dic_name, TranslateDataType::Tpp, GenFile::Failed),
            &folder_from_flat(&self.failed),
        )
    }

    pub fn merge(&mut self, file_name: &str) -> Result<()> {
        self.reload()?;
        let mut out = IndexMap::new();
        for key in self.source.keys() {
            if let Some(v) = self.successful.get(key) {
                out.insert(key.clone(), v.clone());
            } else if let Some(v) = self.failed.get(key) {
                out.insert(key.clone(), v.clone());
            }
        }
        let folder = CsvFolder {
            files: folder_from_flat(&out).0,
        };
        persist::save_csv_folder(&paths::merged_file(&self.dic_name, file_name), &folder)
    }

    pub fn history(&self, count: usize) -> Vec<(String, String)> {
        if count == 0 {
            return Vec::new();
        }
        let start = self.successful.len().saturating_sub(count);
        self.successful
            .iter()
            .skip(start)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }
}

// ───────────────────────────── SRT ─────────────────────────────

#[derive(Clone, Debug)]
pub struct SrtData {
    pub dic_name: String,
    pub source: BTreeMap<i32, SrtItem>,
    pub cleaned: Option<BTreeMap<i32, SrtItem>>,
    pub successful: BTreeMap<i32, SrtItem>,
    pub failed: BTreeMap<i32, SrtItem>,
    pub untranslated: BTreeMap<i32, SrtItem>,
}

impl SrtData {
    pub fn load(dic_name: &str) -> Result<Self> {
        let source_path = paths::task_file(dic_name, TranslateDataType::Srt, GenFile::Source);
        if !source_path.is_file() {
            return Err(AppError::known("不存在原始文件"));
        }
        let source = persist::load_srt(&source_path)?;
        let cleaned_path = paths::task_file(dic_name, TranslateDataType::Srt, GenFile::Cleaned);
        let cleaned = if cleaned_path.is_file() {
            Some(persist::load_srt(&cleaned_path)?)
        } else {
            None
        };
        let successful_path =
            paths::task_file(dic_name, TranslateDataType::Srt, GenFile::Successful);
        let successful = if successful_path.is_file() {
            persist::load_srt(&successful_path)?
        } else {
            BTreeMap::new()
        };
        let failed_path = paths::task_file(dic_name, TranslateDataType::Srt, GenFile::Failed);
        let failed = if failed_path.is_file() {
            persist::load_srt(&failed_path)?
        } else {
            BTreeMap::new()
        };
        Ok(Self {
            dic_name: dic_name.to_string(),
            source,
            cleaned,
            successful,
            failed,
            untranslated: BTreeMap::new(),
        })
    }

    pub fn reload(&mut self) -> Result<()> {
        *self = Self::load(&self.dic_name)?;
        Ok(())
    }

    pub fn is_cleaned(&self) -> bool {
        self.cleaned.is_some()
    }

    pub fn clear(&mut self, rule: &CleanRule, cancelled: &dyn Fn() -> bool) -> Result<()> {
        let mut out = BTreeMap::new();
        let mut t = 1;
        for item in self.source.values() {
            if cancelled() {
                return Err(AppError::known("按下暂停按钮"));
            }
            if rule.keep(&item.text) {
                out.insert(t, item.clone());
                t += 1;
            }
        }
        persist::save_srt(
            &out,
            &paths::task_file(&self.dic_name, TranslateDataType::Srt, GenFile::Cleaned),
        )?;
        self.reload()
    }

    pub fn get_untranslated(&mut self) {
        self.untranslated.clear();
        let Some(cleaned) = &self.cleaned else { return };
        for (k, v) in cleaned {
            if self.successful.contains_key(k) || self.failed.contains_key(k) {
                continue;
            }
            self.untranslated.insert(*k, v.clone());
        }
    }

    pub fn progress(&self) -> f64 {
        let Some(cleaned) = &self.cleaned else {
            return 0.0;
        };
        if cleaned.is_empty() {
            return 100.0;
        }
        (self.successful.len() + self.failed.len()) as f64 / cleaned.len() as f64 * 100.0
    }

    pub fn failed_count(&self) -> usize {
        self.failed.len()
    }

    pub fn clear_failed(&mut self) {
        self.failed.clear();
    }

    pub fn save_successful(&self) -> Result<()> {
        persist::save_srt(
            &self.successful,
            &paths::task_file(&self.dic_name, TranslateDataType::Srt, GenFile::Successful),
        )
    }

    pub fn save_failed(&self) -> Result<()> {
        persist::save_srt(
            &self.failed,
            &paths::task_file(&self.dic_name, TranslateDataType::Srt, GenFile::Failed),
        )
    }

    pub fn merge(&mut self, file_name: &str) -> Result<()> {
        self.reload()?;
        let mut merged = BTreeMap::new();
        for key in self.source.keys() {
            if let Some(v) = self.successful.get(key) {
                merged.insert(*key, v.clone());
            } else if let Some(v) = self.failed.get(key) {
                merged.insert(*key, v.clone());
            }
        }
        let mut renumbered = BTreeMap::new();
        for (i, (_, v)) in merged.into_iter().enumerate() {
            renumbered.insert(i as i32 + 1, v);
        }
        persist::save_srt(&renumbered, &paths::merged_file(&self.dic_name, file_name))
    }

    pub fn history(&self, count: usize) -> Vec<(String, String)> {
        if count == 0 {
            return Vec::new();
        }
        let start = self.successful.len().saturating_sub(count);
        self.successful
            .iter()
            .skip(start)
            .map(|(k, v)| {
                let src = self
                    .cleaned
                    .as_ref()
                    .and_then(|c| c.get(k))
                    .or_else(|| self.source.get(k))
                    .map(|s| s.text.clone())
                    .unwrap_or_default();
                (src, v.text.clone())
            })
            .collect()
    }
}

// ───────────────────────────── TXT ─────────────────────────────

#[derive(Clone, Debug)]
pub struct TxtData {
    pub dic_name: String,
    pub source: Vec<String>,
    pub cleaned: Option<Vec<String>>,
    pub successful: BTreeMap<i64, String>,
    pub failed: BTreeMap<i64, String>,
    pub untranslated: BTreeMap<i64, String>,
}

impl TxtData {
    pub fn load(dic_name: &str) -> Result<Self> {
        let source_path = paths::task_file(dic_name, TranslateDataType::Txt, GenFile::Source);
        if !source_path.is_file() {
            return Err(AppError::known("不存在原始文件"));
        }
        let source = persist::load_txt(&source_path)?;
        let cleaned_path = paths::task_file(dic_name, TranslateDataType::Txt, GenFile::Cleaned);
        let cleaned = if cleaned_path.is_file() {
            Some(persist::load_txt(&cleaned_path)?)
        } else {
            None
        };
        let successful_path =
            paths::task_file(dic_name, TranslateDataType::Txt, GenFile::Successful);
        let successful = if successful_path.is_file() {
            persist::load_int_map_json(&successful_path)?
        } else {
            BTreeMap::new()
        };
        let failed_path = paths::task_file(dic_name, TranslateDataType::Txt, GenFile::Failed);
        let failed = if failed_path.is_file() {
            persist::load_int_map_json(&failed_path)?
        } else {
            BTreeMap::new()
        };
        Ok(Self {
            dic_name: dic_name.to_string(),
            source,
            cleaned,
            successful,
            failed,
            untranslated: BTreeMap::new(),
        })
    }

    pub fn reload(&mut self) -> Result<()> {
        *self = Self::load(&self.dic_name)?;
        Ok(())
    }

    pub fn is_cleaned(&self) -> bool {
        self.cleaned.is_some()
    }

    pub fn clear(&mut self, rule: &CleanRule, cancelled: &dyn Fn() -> bool) -> Result<()> {
        let mut out = Vec::new();
        for line in &self.source {
            if cancelled() {
                return Err(AppError::known("按下暂停按钮"));
            }
            if rule.keep(line) {
                out.push(line.clone());
            }
        }
        persist::save_txt(
            &out,
            &paths::task_file(&self.dic_name, TranslateDataType::Txt, GenFile::Cleaned),
        )?;
        self.reload()
    }

    pub fn get_untranslated(&mut self) {
        self.untranslated.clear();
        let Some(cleaned) = &self.cleaned else { return };
        for (i, line) in cleaned.iter().enumerate() {
            let idx = i as i64;
            if self.successful.contains_key(&idx) || self.failed.contains_key(&idx) {
                continue;
            }
            self.untranslated.insert(idx, line.clone());
        }
    }

    pub fn progress(&self) -> f64 {
        let Some(cleaned) = &self.cleaned else {
            return 0.0;
        };
        if cleaned.is_empty() {
            return 100.0;
        }
        (self.successful.len() + self.failed.len()) as f64 / cleaned.len() as f64 * 100.0
    }

    pub fn failed_count(&self) -> usize {
        self.failed.len()
    }

    pub fn clear_failed(&mut self) {
        self.failed.clear();
    }

    pub fn save_successful(&self) -> Result<()> {
        persist::save_int_map_json(
            &paths::task_file(&self.dic_name, TranslateDataType::Txt, GenFile::Successful),
            &self.successful,
        )
    }

    pub fn save_failed(&self) -> Result<()> {
        persist::save_int_map_json(
            &paths::task_file(&self.dic_name, TranslateDataType::Txt, GenFile::Failed),
            &self.failed,
        )
    }

    pub fn merge(&mut self, file_name: &str) -> Result<()> {
        self.reload()?;
        let mut out: Vec<String> = Vec::new();
        for i in 0..self.source.len() {
            let idx = i as i64;
            if let Some(v) = self.successful.get(&idx) {
                out.push(v.clone());
            } else if let Some(v) = self.failed.get(&idx) {
                out.push(v.clone());
            }
        }
        persist::save_txt(&out, &paths::merged_file(&self.dic_name, file_name))
    }

    pub fn history(&self, count: usize) -> Vec<(String, String)> {
        if count == 0 {
            return Vec::new();
        }
        let start = self.successful.len().saturating_sub(count);
        self.successful
            .iter()
            .skip(start)
            .map(|(k, v)| {
                let src = self
                    .cleaned
                    .as_ref()
                    .and_then(|c| c.get(*k as usize))
                    .or_else(|| self.source.get(*k as usize))
                    .cloned()
                    .unwrap_or_default();
                (src, v.clone())
            })
            .collect()
    }
}

// ───────────────────────────── 统一入口 ─────────────────────────────

#[derive(Clone, Debug)]
pub enum AnyData {
    Kv(KvData),
    Tpp(TppData),
    Srt(SrtData),
    Txt(TxtData),
}

impl AnyData {
    pub fn load(kind: TranslateDataType, dic_name: &str) -> Result<Self> {
        Ok(match kind {
            TranslateDataType::Kv => AnyData::Kv(KvData::load(dic_name)?),
            TranslateDataType::Tpp => AnyData::Tpp(TppData::load(dic_name)?),
            TranslateDataType::Srt => AnyData::Srt(SrtData::load(dic_name)?),
            TranslateDataType::Txt => AnyData::Txt(TxtData::load(dic_name)?),
            TranslateDataType::Unknow => return Err(AppError::known("不支持的翻译文件类型")),
        })
    }

    pub fn reload(&mut self) -> Result<()> {
        match self {
            AnyData::Kv(d) => d.reload(),
            AnyData::Tpp(d) => d.reload(),
            AnyData::Srt(d) => d.reload(),
            AnyData::Txt(d) => d.reload(),
        }
    }

    pub fn is_cleaned(&self) -> bool {
        match self {
            AnyData::Kv(d) => d.is_cleaned(),
            AnyData::Tpp(d) => d.is_cleaned(),
            AnyData::Srt(d) => d.is_cleaned(),
            AnyData::Txt(d) => d.is_cleaned(),
        }
    }

    pub fn clear(&mut self, rule: &CleanRule, cancelled: &dyn Fn() -> bool) -> Result<()> {
        match self {
            AnyData::Kv(d) => d.clear(rule, cancelled),
            AnyData::Tpp(d) => d.clear(rule, cancelled),
            AnyData::Srt(d) => d.clear(rule, cancelled),
            AnyData::Txt(d) => d.clear(rule, cancelled),
        }
    }

    pub fn get_untranslated(&mut self) {
        match self {
            AnyData::Kv(d) => d.get_untranslated(),
            AnyData::Tpp(d) => d.get_untranslated(),
            AnyData::Srt(d) => d.get_untranslated(),
            AnyData::Txt(d) => d.get_untranslated(),
        }
    }

    pub fn progress(&self) -> f64 {
        match self {
            AnyData::Kv(d) => d.progress(),
            AnyData::Tpp(d) => d.progress(),
            AnyData::Srt(d) => d.progress(),
            AnyData::Txt(d) => d.progress(),
        }
    }

    pub fn failed_count(&self) -> usize {
        match self {
            AnyData::Kv(d) => d.failed_count(),
            AnyData::Tpp(d) => d.failed_count(),
            AnyData::Srt(d) => d.failed_count(),
            AnyData::Txt(d) => d.failed_count(),
        }
    }

    pub fn clear_failed(&mut self) {
        match self {
            AnyData::Kv(d) => d.clear_failed(),
            AnyData::Tpp(d) => d.clear_failed(),
            AnyData::Srt(d) => d.clear_failed(),
            AnyData::Txt(d) => d.clear_failed(),
        }
    }

    pub fn save_successful(&self) -> Result<()> {
        match self {
            AnyData::Kv(d) => d.save_successful(),
            AnyData::Tpp(d) => d.save_successful(),
            AnyData::Srt(d) => d.save_successful(),
            AnyData::Txt(d) => d.save_successful(),
        }
    }

    pub fn save_failed(&self) -> Result<()> {
        match self {
            AnyData::Kv(d) => d.save_failed(),
            AnyData::Tpp(d) => d.save_failed(),
            AnyData::Srt(d) => d.save_failed(),
            AnyData::Txt(d) => d.save_failed(),
        }
    }

    pub fn merge(&mut self, file_name: &str) -> Result<()> {
        match self {
            AnyData::Kv(d) => d.merge(file_name),
            AnyData::Tpp(d) => d.merge(file_name),
            AnyData::Srt(d) => d.merge(file_name),
            AnyData::Txt(d) => d.merge(file_name),
        }
    }

    pub fn history(&self, count: usize) -> Vec<(String, String)> {
        match self {
            AnyData::Kv(d) => d.history(count),
            AnyData::Tpp(d) => d.history(count),
            AnyData::Srt(d) => d.history(count),
            AnyData::Txt(d) => d.history(count),
        }
    }
}

/// 对应旧版各 `HasFailedData`：失败文件存在且非空。
pub fn has_failed_data(dic_name: &str, kind: TranslateDataType) -> bool {
    let path = paths::task_file(dic_name, kind, GenFile::Failed);
    if !path.is_file() {
        return false;
    }
    match kind {
        TranslateDataType::Kv => persist::load_kv_json(&path)
            .map(|m| !m.is_empty())
            .unwrap_or(false),
        TranslateDataType::Tpp => load_tpp_folder(&path)
            .map(|f| total(&f) != 0)
            .unwrap_or(false),
        TranslateDataType::Srt => persist::load_srt(&path)
            .map(|m| !m.is_empty())
            .unwrap_or(false),
        TranslateDataType::Txt => persist::load_int_map_json(&path)
            .map(|m| !m.is_empty())
            .unwrap_or(false),
        TranslateDataType::Unknow => false,
    }
}
