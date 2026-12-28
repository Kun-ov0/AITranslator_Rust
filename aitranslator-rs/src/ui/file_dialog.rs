//! 系统文件 / 文件夹选择对话框。
//!
//! Windows / macOS 走 rfd 原生对话框；Linux 开发环境回退到 zenity / kdialog / tkinter。

use std::path::PathBuf;

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub fn pick_files() -> Vec<PathBuf> {
    rfd::FileDialog::new()
        .set_title("请选择待翻译的文本文件")
        .add_filter("待翻译文件(*.json;*.txt;*.srt)", &["json", "txt", "srt"])
        .pick_files()
        .unwrap_or_default()
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub fn pick_model_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("请选择模型文件")
        .add_filter("GGUF 模型 (*.gguf)", &["gguf"])
        .pick_file()
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
pub fn pick_folder() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("请选择T++导出的包含csv文件的文件夹")
        .pick_folder()
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn pick_files() -> Vec<PathBuf> {
    if let Ok(out) = std::process::Command::new("zenity")
        .args([
            "--file-selection",
            "--multiple",
            "--separator=\n",
            "--title=请选择待翻译的文本文件",
            "--file-filter=待翻译文件 (*.json;*.txt;*.srt) | *.json *.txt *.srt",
        ])
        .output()
    {
        if out.status.success() {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(|l| PathBuf::from(l.trim()))
                .filter(|p| !p.as_os_str().is_empty())
                .collect();
        }
        return Vec::new();
    }
    let script = r#"
import sys
try:
    import tkinter as tk
    from tkinter import filedialog
    root = tk.Tk(); root.withdraw()
    paths = filedialog.askopenfilenames(title="请选择待翻译的文本文件", filetypes=[("待翻译文件", "*.json *.txt *.srt")])
    print("\n".join(paths))
except Exception:
    pass
"#;
    if let Ok(out) = std::process::Command::new("python3")
        .arg("-c")
        .arg(script)
        .output()
    {
        return String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| PathBuf::from(l.trim()))
            .filter(|p| !p.as_os_str().is_empty())
            .collect();
    }
    Vec::new()
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn pick_folder() -> Option<PathBuf> {
    if let Ok(out) = std::process::Command::new("zenity")
        .args([
            "--file-selection",
            "--directory",
            "--title=请选择T++导出的包含csv文件的文件夹",
        ])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
        return None;
    }
    let script = r#"
try:
    import tkinter as tk
    from tkinter import filedialog
    root = tk.Tk(); root.withdraw()
    print(filedialog.askdirectory(title="请选择T++导出的包含csv文件的文件夹") or "")
except Exception:
    pass
"#;
    if let Ok(out) = std::process::Command::new("python3")
        .arg("-c")
        .arg(script)
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return Some(PathBuf::from(s));
        }
    }
    None
}
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn pick_model_file() -> Option<PathBuf> {
    if let Ok(out) = std::process::Command::new("zenity")
        .args([
            "--file-selection",
            "--title=请选择模型文件",
            "--file-filter=GGUF 模型 (*.gguf) | *.gguf",
        ])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
        return None;
    }
    let script = r#"
try:
    import tkinter as tk
    from tkinter import filedialog
    root = tk.Tk(); root.withdraw()
    print(filedialog.askopenfilename(title="请选择模型文件", filetypes=[("GGUF 模型", "*.gguf")]) or "")
except Exception:
    pass
"#;
    if let Ok(out) = std::process::Command::new("python3")
        .arg("-c")
        .arg(script)
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return Some(PathBuf::from(s));
        }
    }
    None
}
