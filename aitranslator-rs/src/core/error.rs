//! 统一错误类型。`Known` 里的文案可以直接展示给用户。

use std::fmt;

#[derive(Debug)]
pub enum AppError {
    /// 业务上可预期的错误（校验失败、模板缺失、模型未加载……）。
    Known(String),
    Io(std::io::Error),
    Json(serde_json::Error),
}

impl AppError {
    pub fn known(msg: impl Into<String>) -> Self {
        AppError::Known(msg.into())
    }

    /// 文本内容（去掉前缀后的用户可读消息）。
    pub fn message(&self) -> String {
        match self {
            AppError::Known(m) => m.clone(),
            AppError::Io(e) => format!("文件访问被拒绝或磁盘错误：{e}"),
            AppError::Json(e) => format!("读取Json文件失败：{e}"),
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e)
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Json(e)
    }
}

pub type Result<T> = std::result::Result<T, AppError>;

/// 对应旧版 `KnownException`。
#[macro_export]
macro_rules! known {
    ($($arg:tt)*) => { $crate::core::error::AppError::Known(format!($($arg)*)) };
}
