//! 应用资源：在 gpui-kit 默认图标集之外补充 Lucide 图标，并内嵌 MiSans 字体。

use gpui_kit::assets::{self, IconName};
use gpui_kit::{App, AssetSource, Result, SharedString};
use std::borrow::Cow;

/// 全界面统一字体族（UI、等宽文本与组件库主题均指向它）。
pub const FONT_FAMILY: &str = "MiSans";

/// 随二进制内嵌的 MiSans 字重：常规、中等、半粗、粗体。
const FONT_FILES: [&[u8]; 4] = [
    include_bytes!("../assets/fonts/MiSans-Regular.ttf"),
    include_bytes!("../assets/fonts/MiSans-Medium.ttf"),
    include_bytes!("../assets/fonts/MiSans-Semibold.ttf"),
    include_bytes!("../assets/fonts/MiSans-Bold.ttf"),
];

/// 在创建窗口和套用主题之前，把内嵌的 MiSans 注册到文本系统。
pub fn load_fonts(cx: &App) {
    let fonts: Vec<Cow<'static, [u8]>> = FONT_FILES
        .iter()
        .map(|bytes| Cow::Borrowed(*bytes))
        .collect();
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("[fonts] 加载 MiSans 失败：{err:#}");
    }
}

gpui_kit::assets::icon_assets!(
    ExtraIcons,
    [
        ArrowDownToLine,
        Braces,
        CircleQuestionMark,
        Flag,
        FlaskConical,
        GitMerge,
        Languages,
        ListTodo,
        PenLine,
        RotateCcw,
        Save,
        ScrollText,
        Settings2,
        SlidersHorizontal,
        Trash,
        X,
    ]
);

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[allow(dead_code)]
fn _keep(_: IconName) {}
