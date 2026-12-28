//! 任务列表：扫描 `翻译数据/` 目录，区分未完成 / 已完成。

use std::path::Path;

use crate::core::config::TaskState;
use crate::core::error::Result;
use crate::core::paths;
use crate::core::task::Task;

#[derive(Debug, Default, Clone)]
pub struct TaskStore {
    pub unfinished: Vec<Task>,
    pub completed: Vec<Task>,
    /// 正在执行的任务 `dic_name`（同一时间只跑一个）。
    pub active: Option<String>,
}

impl TaskStore {
    /// 从磁盘恢复全部任务。上次异常退出残留的中间态统一归为「已暂停」。
    pub fn load() -> Self {
        let mut store = Self::default();
        let root = paths::translated_root();
        let Ok(rd) = std::fs::read_dir(&root) else {
            return store;
        };
        let mut dirs: Vec<std::path::PathBuf> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        for dir in dirs {
            if !dir.join(paths::TASK_CONFIG_FILE).is_file() {
                continue;
            }
            match Task::load_from_dir(&dir) {
                Ok(mut task) => {
                    if is_transient(task.state) {
                        task.state = TaskState::Pause;
                        task.speed = 0.0;
                        let _ = task.save_config();
                    }
                    store.add(task);
                }
                Err(err) => {
                    eprintln!("[store] 跳过无法读取的任务 {}：{err}", dir.display());
                }
            }
        }
        store
    }

    pub fn add(&mut self, task: Task) {
        if task.state == TaskState::Completed {
            self.completed.push(task);
        } else {
            self.unfinished.push(task);
        }
    }

    pub fn find(&self, dic_name: &str) -> Option<&Task> {
        self.unfinished
            .iter()
            .chain(self.completed.iter())
            .find(|t| t.dic_name == dic_name)
    }

    pub fn find_mut(&mut self, dic_name: &str) -> Option<&mut Task> {
        self.unfinished
            .iter_mut()
            .chain(self.completed.iter_mut())
            .find(|t| t.dic_name == dic_name)
    }

    /// 任务状态变为已完成：从「未完成」移到「已完成」。
    pub fn mark_completed(&mut self, dic_name: &str) {
        if let Some(pos) = self.unfinished.iter().position(|t| t.dic_name == dic_name) {
            let mut task = self.unfinished.remove(pos);
            task.state = TaskState::Completed;
            task.speed = 0.0;
            task.progress = 100.0;
            self.completed.push(task);
        }
    }

    /// 删除任务（内存 + 任务目录）。
    pub fn remove(&mut self, dic_name: &str) -> Result<()> {
        self.unfinished.retain(|t| t.dic_name != dic_name);
        self.completed.retain(|t| t.dic_name != dic_name);
        if self.active.as_deref() == Some(dic_name) {
            self.active = None;
        }
        let dir = paths::task_dir(dic_name);
        if dir.exists() {
            crate::engine::fs_util::delete_task_dir(&dir)?;
        }
        Ok(())
    }
}

fn is_transient(state: TaskState) -> bool {
    matches!(
        state,
        TaskState::Cleaning | TaskState::WaitPause | TaskState::Translating | TaskState::Merging
    )
}

pub fn exists_dir(path: &Path) -> bool {
    path.is_dir()
}
