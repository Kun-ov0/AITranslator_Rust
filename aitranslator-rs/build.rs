fn main() {
    // 用目标平台判断而非 #[cfg(target_os)]：build.rs 在宿主机编译，WSL 交叉编译 Windows 时宿主机是 Linux。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/Icon.ico");
        println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
        let version = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
        let mut res = winresource::WindowsResource::new();
        // GPUI Windows 后端通过资源 ID 1 加载窗口/任务栏图标；Icon.ico 内置多尺寸。
        res.set_icon_with_id("assets/Icon.ico", "1");
        res.set("ProductName", "AITranslator");
        res.set("FileDescription", "AITranslator");
        res.set("FileVersion", version.as_str());
        res.set("ProductVersion", version.as_str());
        res.set("OriginalFilename", "aitranslator.exe");
        if let Err(e) = res.compile() {
            eprintln!("cargo:warning=嵌入 Windows 图标/版本资源失败：{e}");
        }
    }
}
