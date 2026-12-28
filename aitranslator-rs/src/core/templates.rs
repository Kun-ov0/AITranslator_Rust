//! 模板、规则脚本与加载器预设的磁盘扫描。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::config::{CommunicatorConfig, TemplateConfigData, TemplateKind};
use crate::core::error::{AppError, Result};
use crate::core::paths;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateItem {
    pub name: String,
    pub path: PathBuf,
}

impl TemplateItem {
    pub fn display_name(&self) -> &str {
        &self.name
    }
}

#[derive(Clone, Debug, Default)]
pub struct TemplateDic {
    pub name: String,
    pub dir: PathBuf,
    pub prompt: Vec<TemplateItem>,
    pub replace: Vec<TemplateItem>,
    pub clean: Vec<TemplateItem>,
    pub verification: Vec<TemplateItem>,
}

#[derive(Clone, Debug, Default)]
pub struct TemplateStore {
    /// `模板/*.json` 翻译模板配置（游戏 日→中 ChatML …）
    pub template_configs: Vec<TemplateItem>,
    /// `模板/<目录>/` 一组提示词 / 替换词 / 清理规则 / 校验规则
    pub template_dics: Vec<TemplateDic>,
    /// `加载器/内置加载器/对话格式/*.csx`
    pub instructs: Vec<TemplateItem>,
    /// `加载器/*.json` 通讯器预设
    pub communicators: Vec<TemplateItem>,
}

fn list_files(dir: &Path, ext: &str) -> Vec<TemplateItem> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<TemplateItem> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case(ext))
                .unwrap_or(false)
        })
        .filter_map(|p| {
            let name = p.file_stem()?.to_str()?.to_string();
            Some(TemplateItem { name, path: p })
        })
        .collect();
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items
}

fn list_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs
}

impl TemplateStore {
    /// 扫描模板与加载器目录。目录不存在时返回空列表，不报错。
    pub fn scan() -> Self {
        let tpl_root = paths::templates_root();
        let template_configs = list_files(&tpl_root, "json");

        let template_dics = list_dirs(&tpl_root)
            .into_iter()
            .filter_map(|dir| {
                let name = dir.file_name()?.to_str()?.to_string();
                // 约定：目录下有 提示词/ 或 清理规则/ 之类子目录才算模板目录
                let has_any = [
                    paths::PROMPT_DIR,
                    paths::REPLACE_DIR,
                    paths::CLEAN_DIR,
                    paths::VERIFY_DIR,
                ]
                .iter()
                .any(|sub| dir.join(sub).is_dir());
                if !has_any {
                    return None;
                }
                Some(TemplateDic {
                    prompt: list_files(&dir.join(paths::PROMPT_DIR), "json"),
                    replace: list_files(&dir.join(paths::REPLACE_DIR), "json"),
                    clean: list_files(&dir.join(paths::CLEAN_DIR), "csx"),
                    verification: list_files(&dir.join(paths::VERIFY_DIR), "csx"),
                    dir,
                    name,
                })
            })
            .collect();

        let instructs = list_files(&paths::instruct_root(), "csx");
        let communicators = list_files(&paths::communicators_root(), "json");

        Self {
            template_configs,
            template_dics,
            instructs,
            communicators,
        }
    }

    pub fn dic(&self, name: &str) -> Option<&TemplateDic> {
        self.template_dics.iter().find(|d| d.name == name)
    }

    pub fn has_template_config(&self, name: &str) -> bool {
        paths::template_config_file(name).is_file()
    }

    pub fn find_file(&self, kind: TemplateKind, name: &str) -> Option<PathBuf> {
        match kind {
            TemplateKind::Prompt => self
                .template_dics
                .iter()
                .flat_map(|d| d.prompt.iter())
                .find(|t| t.name == name)
                .map(|t| t.path.clone()),
            TemplateKind::Replace => self
                .template_dics
                .iter()
                .flat_map(|d| d.replace.iter())
                .find(|t| t.name == name)
                .map(|t| t.path.clone()),
            TemplateKind::Clean => self
                .template_dics
                .iter()
                .flat_map(|d| d.clean.iter())
                .find(|t| t.name == name)
                .map(|t| t.path.clone()),
            TemplateKind::Verification => self
                .template_dics
                .iter()
                .flat_map(|d| d.verification.iter())
                .find(|t| t.name == name)
                .map(|t| t.path.clone()),
            TemplateKind::Instruct => self
                .instructs
                .iter()
                .find(|t| t.name == name)
                .map(|t| t.path.clone()),
            TemplateKind::Communicator => self
                .communicators
                .iter()
                .find(|t| t.name == name)
                .map(|t| t.path.clone()),
        }
    }
}

// ───────────────────────────── 读写模板配置 / 通讯器预设 ─────────────────────────────

fn read_text_stripped_bom(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    let bytes = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &bytes[3..]
    } else {
        &bytes[..]
    };
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

pub fn load_template_config(name: &str) -> Result<TemplateConfigData> {
    let path = paths::template_config_file(name);
    if !path.is_file() {
        return Err(AppError::known(format!(
            "翻译配置文件[{name}]不存在，请确认配置文件是否已被删除"
        )));
    }
    let text = read_text_stripped_bom(&path)?;
    let mut data: TemplateConfigData = serde_json::from_str(&text)?;
    data.verify();
    Ok(data)
}

pub fn save_template_config(name: &str, data: &TemplateConfigData) -> Result<()> {
    let mut data = data.clone();
    data.verify();
    let text = serde_json::to_string_pretty(&data)?;
    std::fs::write(paths::template_config_file(name), text)?;
    Ok(())
}

pub fn load_communicator_item(item: &TemplateItem) -> Result<CommunicatorConfig> {
    let text = read_text_stripped_bom(&item.path)?;
    Ok(serde_json::from_str(&text)?)
}

pub fn load_communicator(name: &str) -> Result<CommunicatorConfig> {
    let path = paths::template_file("", TemplateKind::Communicator, name);
    if !path.is_file() {
        return Err(AppError::known(format!("通讯器预设[{name}]不存在")));
    }
    let text = read_text_stripped_bom(&path)?;
    Ok(serde_json::from_str(&text)?)
}

// ───────────────────────────── 提示词 / 替换词 ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PromptMessage {
    pub role: String,
    pub content: String,
}

pub fn load_prompt(path: &Path) -> Result<Vec<crate::core::config::ExampleDialogue>> {
    let text = read_text_stripped_bom(path)?;
    let msgs: Vec<PromptMessage> = serde_json::from_str(&text)?;
    Ok(msgs
        .into_iter()
        .map(|m| crate::core::config::ExampleDialogue::new(m.role, m.content))
        .collect())
}

pub fn save_prompt(path: &Path, msgs: &[crate::core::config::ExampleDialogue]) -> Result<()> {
    let list: Vec<PromptMessage> = msgs
        .iter()
        .map(|m| PromptMessage {
            role: m.role.clone(),
            content: m.content.clone(),
        })
        .collect();
    std::fs::write(path, serde_json::to_string_pretty(&list)?)?;
    Ok(())
}

pub fn load_replace(path: &Path) -> Result<Vec<(String, String)>> {
    let text = read_text_stripped_bom(path)?;
    let map: indexmap::IndexMap<String, String> = serde_json::from_str(&text)?;
    Ok(map.into_iter().collect())
}

pub fn save_replace(path: &Path, pairs: &[(String, String)]) -> Result<()> {
    let map: indexmap::IndexMap<&str, &str> = pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    std::fs::write(path, serde_json::to_string_pretty(&map)?)?;
    Ok(())
}
