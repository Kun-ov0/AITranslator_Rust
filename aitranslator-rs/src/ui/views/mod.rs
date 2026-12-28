//! 六个视图 + 渲染分发。

pub mod completed;
pub mod logs;
pub mod manual;
pub mod settings;
pub mod template;
pub mod translating;

use gpui_kit::{AnyElement, Context, Window};

use crate::app::{ActiveView, AppRoot};
use crate::theme::Tokens;

pub fn render_view(
    root: &mut AppRoot,
    tk: &Tokens,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    match root.active {
        ActiveView::Translating => translating::render(root, tk, window, cx),
        ActiveView::Completed => completed::render(root, tk, window, cx),
        ActiveView::Manual => manual::render(root, tk, window, cx),
        ActiveView::Settings => settings::render(root, tk, window, cx),
        ActiveView::Templates => template::render(root, tk, window, cx),
        ActiveView::Logs => logs::render(root, tk, window, cx),
    }
}
