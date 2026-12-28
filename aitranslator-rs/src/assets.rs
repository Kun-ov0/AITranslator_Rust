//! 应用图标资源：在 gpui-kit 默认图标集之外补充本界面用到的 Lucide 图标。

use gpui_kit::assets::{self, IconName};
use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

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
