//! 磁盘路径约定，与旧版 `PublicParams` 保持一致（相对可执行文件目录）。

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// 加载器（通讯器预设 + 对话格式脚本）目录名。
pub const COMMUNICATOR_DIR: &str = "加载器";
/// 内置加载器对话格式脚本目录名。
pub const INSTRUCT_DIR: &str = "加载器/内置加载器/对话格式";
/// 模板根目录名。
pub const TEMPLATES_DIR: &str = "模板";
pub const REPLACE_DIR: &str = "名词替换";
pub const PROMPT_DIR: &str = "提示词";
pub const CLEAN_DIR: &str = "清理规则";
pub const VERIFY_DIR: &str = "校验规则";
/// 翻译任务数据目录名。
pub const TRANSLATED_DIR: &str = "翻译数据";
/// 内置参数目录名。
pub const PARAMS_DIR: &str = "内置参数";
/// 基础配置文件。
pub const CONFIG_FILE: &str = "Config.json";
/// 屏蔽列表（可选）。
pub const BLOCK_FILE: &str = "内置参数/屏蔽列表.json";
/// 任务配置文件。
pub const TASK_CONFIG_FILE: &str = "配置文件.json";

/// 生成文件类型（对应旧版 `GenerateFileType`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenFile {
    Source,
    Cleaned,
    Successful,
    Failed,
    Merged,
    Config,
}

static DATA_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// 数据根目录：默认是可执行文件所在目录；测试可用 `AITRANSLATOR_DATA_DIR` 覆盖。
/// 必须在 UI 启动前调用 `init_root`（或依赖惰性探测）。
pub fn init_root(dir: PathBuf) {
    let _ = DATA_ROOT.set(dir);
}

pub fn root() -> PathBuf {
    if let Some(dir) = DATA_ROOT.get() {
        return dir.clone();
    }
    if let Ok(dir) = std::env::var("AITRANSLATOR_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 开发/测试时允许显式覆盖根目录。
pub fn set_root(dir: &Path) {
    let _ = DATA_ROOT.set(dir.to_path_buf());
}

pub fn data_root() -> PathBuf {
    root()
}

pub fn config_path() -> PathBuf {
    root().join(CONFIG_FILE)
}

pub fn translated_root() -> PathBuf {
    root().join(TRANSLATED_DIR)
}

pub fn templates_root() -> PathBuf {
    root().join(TEMPLATES_DIR)
}

pub fn communicators_root() -> PathBuf {
    root().join(COMMUNICATOR_DIR)
}

pub fn instruct_root() -> PathBuf {
    root().join(INSTRUCT_DIR)
}

pub fn task_dir(dic_name: &str) -> PathBuf {
    translated_root().join(dic_name)
}

/// 对应旧版 `PublicParams.GetFileName(dicName, dataType, fileType)`。
pub fn task_file(
    dic_name: &str,
    data_type: crate::core::config::TranslateDataType,
    file: GenFile,
) -> PathBuf {
    use crate::core::config::TranslateDataType as T;
    let dir = task_dir(dic_name);
    match file {
        GenFile::Config => dir.join(TASK_CONFIG_FILE),
        GenFile::Merged => unreachable!("merged 文件名依赖原文件名，使用 task_file_named"),
        _ => match data_type {
            T::Kv => match file {
                GenFile::Source => dir.join("原始数据.json"),
                GenFile::Cleaned => dir.join("清理后的数据.json"),
                GenFile::Successful => dir.join("翻译成功.json"),
                GenFile::Failed => dir.join("翻译失败.json"),
                _ => unreachable!(),
            },
            T::Srt => match file {
                GenFile::Source => dir.join("原始数据.srt"),
                GenFile::Cleaned => dir.join("清理后的数据.srt"),
                GenFile::Successful => dir.join("翻译成功.srt"),
                GenFile::Failed => dir.join("翻译失败.srt"),
                _ => unreachable!(),
            },
            T::Txt => match file {
                GenFile::Source => dir.join("原始数据.txt"),
                GenFile::Cleaned => dir.join("清理后的数据.txt"),
                GenFile::Successful => dir.join("翻译成功.json"),
                GenFile::Failed => dir.join("翻译失败.json"),
                _ => unreachable!(),
            },
            T::Tpp => match file {
                // T++ 的原始数据是一个文件夹
                GenFile::Source => dir.join("原始数据"),
                GenFile::Cleaned => dir.join("清理后的数据.json"),
                GenFile::Successful => dir.join("翻译成功.json"),
                GenFile::Failed => dir.join("翻译失败.json"),
                _ => unreachable!(),
            },
            T::Unknow => dir.join("未知"),
        },
    }
}

/// 合并输出文件：`翻译数据/<dicName>/<原文件名>`。
pub fn merged_file(dic_name: &str, file_name: &str) -> PathBuf {
    task_dir(dic_name).join(file_name)
}

pub fn template_config_file(name: &str) -> PathBuf {
    templates_root().join(format!("{name}.json"))
}

pub fn template_file(dic: &str, kind: crate::core::config::TemplateKind, name: &str) -> PathBuf {
    use crate::core::config::TemplateKind as K;
    match kind {
        K::Prompt => templates_root()
            .join(dic)
            .join(PROMPT_DIR)
            .join(format!("{name}.json")),
        K::Replace => templates_root()
            .join(dic)
            .join(REPLACE_DIR)
            .join(format!("{name}.json")),
        K::Clean => templates_root()
            .join(dic)
            .join(CLEAN_DIR)
            .join(format!("{name}.csx")),
        K::Verification => templates_root()
            .join(dic)
            .join(VERIFY_DIR)
            .join(format!("{name}.csx")),
        K::Instruct => instruct_root().join(format!("{name}.csx")),
        K::Communicator => communicators_root().join(format!("{name}.json")),
    }
}
