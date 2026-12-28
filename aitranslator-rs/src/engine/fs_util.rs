//! 文件系统辅助。

use std::path::Path;

use crate::core::error::{AppError, Result};

/// 删除一个任务目录（对应旧版 `FileSystem.DeleteDirectory`）。
/// 优先尝试移入回收站，失败或平台不支持时退回直接删除。
pub fn delete_task_dir(dir: &Path) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    match trash::delete(dir) {
        Ok(()) => Ok(()),
        Err(e) => Err(AppError::known(format!("移入回收站失败：{e}"))),
    }
}

/// 在系统文件管理器中打开目录。
pub fn open_in_file_manager(path: &Path) -> Result<()> {
    let path = if path.exists() {
        path.to_path_buf()
    } else {
        return Err(AppError::known("目录已被删除，无法打开文件夹"));
    };
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(path.as_os_str())
            .spawn()
            .map_err(|e| AppError::known(format!("打开文件夹失败：{e}")))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path.as_os_str())
            .spawn()
            .map_err(|e| AppError::known(format!("打开文件夹失败：{e}")))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(path.as_os_str())
            .spawn()
            .map_err(|e| AppError::known(format!("打开文件夹失败：{e}")))?;
    }
    Ok(())
}
/// 用系统默认程序打开文件（对应旧版 `Process.Start(file)`）。
pub fn open_file(path: &Path) -> Result<()> {
    if !path.exists() {
        return Err(AppError::known("文件已被删除，无法打开"));
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &path.to_string_lossy()])
            .spawn()
            .map_err(|e| AppError::known(format!("打开文件失败：{e}")))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path.as_os_str())
            .spawn()
            .map_err(|e| AppError::known(format!("打开文件失败：{e}")))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(path.as_os_str())
            .spawn()
            .map_err(|e| AppError::known(format!("打开文件失败：{e}")))?;
    }
    Ok(())
}

/// 用系统默认浏览器打开链接。
pub fn open_url(url: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map_err(|e| AppError::known(format!("跳转链接失败：{e}")))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| AppError::known(format!("跳转链接失败：{e}")))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| AppError::known(format!("跳转链接失败：{e}")))?;
    }
    Ok(())
}
