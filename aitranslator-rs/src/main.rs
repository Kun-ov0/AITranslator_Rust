#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(
    clippy::collapsible_if,
    clippy::type_complexity,
    clippy::too_many_arguments
)]

//! AITranslator 桌面端入口。

use std::path::PathBuf;

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, KeyBinding, Point, TitlebarOptions, Window, WindowBounds, WindowDecorations,
    WindowOptions, point, px, size,
};

use aitranslator::app::AppRoot;
use aitranslator::assets::AppAssets;
use aitranslator::core::paths;
use aitranslator::theme;
use aitranslator::ui;

fn main() {
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            aitranslator::assets::load_fonts(cx);
            theme::apply(cx);

            // 数据根目录：默认可执行文件所在目录；开发时可用环境变量覆盖。
            if let Ok(dir) = std::env::var("AITRANSLATOR_DATA_DIR") {
                if !dir.is_empty() {
                    paths::init_root(PathBuf::from(dir));
                }
            }

            cx.bind_keys([
                KeyBinding::new("ctrl-1", ui::View1, Some("AITranslator")),
                KeyBinding::new("ctrl-2", ui::View2, Some("AITranslator")),
                KeyBinding::new("ctrl-3", ui::View3, Some("AITranslator")),
                KeyBinding::new("ctrl-4", ui::View4, Some("AITranslator")),
                KeyBinding::new("ctrl-5", ui::View5, Some("AITranslator")),
                KeyBinding::new("ctrl-6", ui::View6, Some("AITranslator")),
                KeyBinding::new("ctrl-enter", ui::ManualTranslate, Some("AITranslator")),
                KeyBinding::new("escape", ui::CloseOverlay, Some("AITranslator")),
            ]);

            let bounds =
                Bounds::centered(None, size(px(theme::WIN_W), px(theme::WIN_H)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // 默认 480×760 竖版，同时作为最小尺寸；可自由放大。
                window_min_size: Some(size(px(theme::WIN_MIN_W), px(theme::WIN_MIN_H))),
                titlebar: Some(TitlebarOptions {
                    title: Some("AI Translator".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                window_decorations: Some(WindowDecorations::Client),
                is_resizable: true,
                is_minimizable: true,
                is_movable: true,
                focus: true,
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window: &mut Window, cx: &mut App| {
                let root = cx.new(|cx| AppRoot::new(window, cx));
                let handle = root.read(cx).focus.clone();
                window.focus(&handle, cx);
                root
            })
            .detach();
        });
}

#[allow(dead_code)]
fn _unused_point() -> Point<gpui_kit::Pixels> {
    point(px(0.0), px(0.0))
}
