//! UI 层：主壳、侧栏、区块头、各视图、模型面板与对话框。

pub mod dialogs;
pub mod file_dialog;
pub mod header;
pub mod model_panel;
pub mod shell;
pub mod sidebar;
pub mod views;
pub mod widgets;

use gpui_kit::actions;

actions!(
    aitranslator,
    [
        View1,
        View2,
        View3,
        View4,
        View5,
        View6,
        ManualTranslate,
        CloseOverlay,
    ]
);
