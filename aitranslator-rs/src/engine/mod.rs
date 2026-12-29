//! 翻译引擎：持久化、规则、换行处理、通讯器与执行器。

pub mod communicator;
pub mod fs_util;
pub mod line_break;
pub mod persist;
pub mod prompt;
pub mod rules;
pub mod thinking;
pub mod runner;
pub mod speed;
pub mod translate_data;

pub use runner::{CancelFlag, EngineEvent, Outcome, RunConfig, spawn};
