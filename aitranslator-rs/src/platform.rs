//! 桌面集成：Windows 系统托盘与窗口显示/隐藏。其他平台使用最小化/激活回退。

use gpui_kit::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraySignal {
    Show,
    Quit,
}

#[cfg(target_os = "windows")]
mod imp {
    use super::TraySignal;
    use gpui_kit::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
    use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Tray {
        _icon: TrayIcon,
        quit_id: MenuId,
    }

    pub fn init_tray() -> Option<Tray> {
        let bytes = include_bytes!("../assets/Icon.ico");
        let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Ico)
            .ok()?
            .to_rgba8();
        // 托盘图标用 32px 基准，避免 Windows 把 256px 大图直接缩到 16/20/24px 发糊。
        let img = image::imageops::resize(&img, 32, 32, image::imageops::FilterType::Lanczos3);
        let icon = Icon::from_rgba(img.into_raw(), 32, 32).ok()?;
        let menu = Menu::new();
        let quit = MenuItem::with_id(
            "quit",
            "退出",
            true,
            None::<tray_icon::menu::accelerator::Accelerator>,
        );
        menu.append(&quit).ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("AI Translator")
            .with_icon(icon)
            .build()
            .ok()?;
        Some(Tray {
            _icon: tray,
            quit_id: quit.id().clone(),
        })
    }

    pub fn poll_tray(tray: &Tray) -> Vec<TraySignal> {
        let mut out = Vec::new();
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = ev
            {
                out.push(TraySignal::Show);
            }
        }
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id() == &tray.quit_id {
                out.push(TraySignal::Quit);
            }
        }
        out
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindow(hwnd: *mut core::ffi::c_void, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut core::ffi::c_void) -> i32;
    }

    fn hwnd(window: &Window) -> Option<*mut core::ffi::c_void> {
        let handle = <Window as HasWindowHandle>::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut core::ffi::c_void),
            _ => None,
        }
    }

    pub fn hide_window(window: &mut Window) {
        if let Some(h) = hwnd(window) {
            unsafe {
                ShowWindow(h, 0); // SW_HIDE
            }
        } else {
            window.minimize_window();
        }
    }

    pub fn show_window(window: &mut Window) {
        if let Some(h) = hwnd(window) {
            unsafe {
                ShowWindow(h, 5); // SW_SHOW
                SetForegroundWindow(h);
            }
        }
        window.activate_window();
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::TraySignal;
    use gpui_kit::Window;

    pub struct Tray;

    pub fn init_tray() -> Option<Tray> {
        None
    }

    pub fn poll_tray(_tray: &Tray) -> Vec<TraySignal> {
        Vec::new()
    }

    pub fn hide_window(window: &mut Window) {
        window.minimize_window();
    }

    pub fn show_window(window: &mut Window) {
        window.activate_window();
    }
}

pub use imp::Tray;

pub fn init_tray() -> Option<Tray> {
    imp::init_tray()
}

pub fn poll_tray(tray: &Tray) -> Vec<TraySignal> {
    imp::poll_tray(tray)
}

pub fn hide_window(window: &mut Window) {
    imp::hide_window(window)
}

pub fn show_window(window: &mut Window) {
    imp::show_window(window)
}
