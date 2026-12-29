//! 翻译任务模型：一个任务对应 `翻译数据/<dicName>/` 下的全部状态。

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::config::{
    ConfigSaveSet, ConfigSaveTranslate, TaskState, TemplateConfigData, TranslateDataType,
};
use crate::core::error::{AppError, Result};
use crate::core::paths::{self, GenFile};
use crate::engine::persist;

/// 运行时任务对象。`speed` / `active` 只在内存中维护。
#[derive(Clone, Debug)]
pub struct Task {
    pub dic_name: String,
    pub file_name: String,
    pub kind: TranslateDataType,
    pub template_config: Option<String>,
    pub replaces: Vec<(String, String)>,
    pub state: TaskState,
    pub progress: f64,
    /// 当前翻译速度（条/秒，最近 3 秒滚动窗口），仅运行中有效。
    pub speed: f64,
}

static DIC_COUNTER: AtomicU64 = AtomicU64::new(0);

fn random_dic_name() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mix = nanos ^ ((DIC_COUNTER.fetch_add(1, Ordering::Relaxed) as u128) << 37);
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut out = String::new();
    let mut v = mix;
    for i in 0..11 {
        if i == 8 {
            out.push('.');
        }
        out.push(ALPHABET[(v % ALPHABET.len() as u128) as usize] as char);
        v /= ALPHABET.len() as u128;
        if v == 0 {
            v = (nanos >> (i % 16)) + i as u128 + 7;
        }
    }
    out
}

fn new_dic_dir() -> Result<String> {
    for _ in 0..16 {
        let name = random_dic_name();
        let dir = paths::task_dir(&name);
        if !dir.exists() {
            std::fs::create_dir_all(&dir)?;
            return Ok(name);
        }
    }
    Err(AppError::known("无法创建任务目录，请检查磁盘空间"))
}

impl Task {
    fn from_new(
        kind: TranslateDataType,
        file_name: String,
        dic_name: String,
        set: &ConfigSaveSet,
    ) -> Self {
        let tpl = set.default_template(kind);
        Self {
            dic_name,
            file_name,
            kind,
            template_config: if tpl.is_empty() {
                None
            } else {
                Some(tpl.to_string())
            },
            replaces: Vec::new(),
            state: TaskState::Initialized,
            progress: 0.0,
            speed: 0.0,
        }
    }

    /// 从 `.json` / `.srt` / `.txt` 文件创建任务：解析并规格化后写入任务目录。
    pub fn create_from_file(path: &Path, set: &ConfigSaveSet) -> Result<Self> {
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| AppError::known("无效的文件路径"))?
            .to_string();
        if !path.is_file() {
            return Err(AppError::known(format!("文件不存在：[{}]", path.display())));
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let kind = match ext.as_str() {
            "json" => TranslateDataType::Kv,
            "srt" => TranslateDataType::Srt,
            "txt" => TranslateDataType::Txt,
            _ => return Err(AppError::known("不支持的翻译文件类型")),
        };

        // 先解析校验，成功后再落盘，避免产生垃圾目录。
        enum Prepared {
            Kv(indexmap::IndexMap<String, String>),
            Srt(std::collections::BTreeMap<i32, persist::SrtData>),
            Txt(Vec<String>),
        }
        let prepared = match kind {
            TranslateDataType::Kv => Prepared::Kv(persist::load_kv_json(path)?),
            TranslateDataType::Srt => Prepared::Srt(persist::load_srt(path)?),
            TranslateDataType::Txt => Prepared::Txt(persist::load_txt(path)?),
            _ => unreachable!(),
        };

        let dic_name = new_dic_dir()?;
        let source = paths::task_file(&dic_name, kind, GenFile::Source);
        match prepared {
            Prepared::Kv(m) => persist::save_kv_json(&source, &m)?,
            Prepared::Srt(m) => persist::save_srt(&m, &source)?,
            Prepared::Txt(l) => persist::save_txt(&l, &source)?,
        }

        let task = Self::from_new(kind, file_name, dic_name, set);
        task.save_config()?;
        Ok(task)
    }

    /// 从 T++ 导出的 csv 文件夹创建任务。
    pub fn create_from_folder(dir: &Path, set: &ConfigSaveSet) -> Result<Self> {
        let file_name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| AppError::known("无效的文件夹路径"))?
            .to_string();
        if !dir.is_dir() {
            return Err(AppError::known(
                "无效的文件夹，请确保是Translator++导出的包含csv文件的文件夹",
            ));
        }
        let folder = persist::load_csv_folder(dir)?;
        if folder.total_count() == 0 {
            return Err(AppError::known(
                "无效的文件夹，请确保是Translator++导出的包含csv文件的文件夹",
            ));
        }
        let dic_name = new_dic_dir()?;
        let source = paths::task_file(&dic_name, TranslateDataType::Tpp, GenFile::Source);
        persist::save_csv_folder(&source, &folder)?;
        let task = Self::from_new(TranslateDataType::Tpp, file_name, dic_name, set);
        task.save_config()?;
        Ok(task)
    }

    /// 从 `翻译数据/<dicName>/配置文件.json` 恢复任务。
    pub fn load_from_dir(dir: &Path) -> Result<Self> {
        let dic_name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| AppError::known("无效的任务目录"))?
            .to_string();
        let cfg_path = dir.join(paths::TASK_CONFIG_FILE);
        let cfg: ConfigSaveTranslate = persist::json_load(&cfg_path)?;
        let replaces = crate::core::config::replaces_from_config(&cfg);
        Ok(Self {
            dic_name,
            file_name: cfg.file_name,
            template_config: cfg.template_config.filter(|s| !s.is_empty()),
            kind: cfg.translate_type,
            replaces,
            state: cfg.state,
            progress: cfg.progress,
            speed: 0.0,
        })
    }

    pub fn config_path(&self) -> std::path::PathBuf {
        paths::task_file(&self.dic_name, self.kind, GenFile::Config)
    }

    pub fn dir(&self) -> std::path::PathBuf {
        paths::task_dir(&self.dic_name)
    }

    pub fn save_config(&self) -> Result<()> {
        let mut replaces = serde_json::Map::new();
        for (k, v) in &self.replaces {
            replaces.insert(k.clone(), serde_json::Value::String(v.clone()));
        }
        let cfg = ConfigSaveTranslate {
            file_name: self.file_name.clone(),
            template_config: self.template_config.clone(),
            translate_type: self.kind,
            progress: self.progress,
            replaces,
            state: self.state,
        };
        persist::json_save(&self.config_path(), &cfg)
    }

    /// 读取任务绑定的模板配置（`模板/<模板名>.json`）。
    pub fn template_params(&self) -> Result<TemplateConfigData> {
        let name = self
            .template_config
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| AppError::known("请先配置翻译模板"))?;
        crate::core::templates::load_template_config(name)
    }

    pub fn has_failed_data(&self) -> bool {
        crate::engine::translate_data::has_failed_data(&self.dic_name, self.kind)
    }

    pub fn is_running(&self) -> bool {
        matches!(
            self.state,
            TaskState::Cleaning
                | TaskState::Translating
                | TaskState::WaitPause
                | TaskState::Merging
        )
    }
}
