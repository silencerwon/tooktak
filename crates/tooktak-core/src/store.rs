//! Store folder access: loading, safe writes, number assignment. See `research.md` R5, R7, R8.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::Timelike;

use crate::model::{Due, FORMAT_VERSION, Status, Task};
use crate::{Error, Problem, ProblemKind, Timestamp, format, order, slug, validate};

/// A task together with its file path relative to the store root.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredTask {
    pub task: Task,
    pub file: String,
}

#[derive(Debug, Default)]
pub struct LoadReport {
    pub tasks: Vec<StoredTask>,
    pub problems: Vec<Problem>,
}

/// Input for registering a task. Values are already validated.
#[derive(Debug, Clone, Default)]
pub struct NewTask {
    pub title: String,
    pub detail: String,
    pub status: Option<Status>,
    pub order: Option<u32>,
    pub due: Option<Due>,
}

impl NewTask {
    /// Checks the input without touching the store. Returns the trimmed title.
    pub fn validate(&self) -> Result<String, Error> {
        let title = validate::title(&self.title)?;
        if let Some(order) = self.order {
            validate::order(order)?;
            if self.status.is_some_and(Status::is_finished) {
                return Err(Error::OrderOnFinished);
            }
        }
        Ok(title)
    }
}

#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

const TASKS_DIR: &str = "tasks";
const TRASH_TASKS_DIR: &str = "trash/tasks";

impl Store {
    /// Opens an existing store folder.
    pub fn open(root: impl Into<PathBuf>) -> Result<Store, Error> {
        let root = root.into();
        if !root.is_dir() {
            return Err(Error::StoreUnavailable {
                path: root,
                reason: "폴더가 없음".to_string(),
            });
        }
        Ok(Store { root })
    }

    /// Opens a store folder, creating it when missing.
    pub fn open_or_create(root: impl Into<PathBuf>) -> Result<Store, Error> {
        let root = root.into();
        fs::create_dir_all(root.join(TASKS_DIR)).map_err(|error| Error::StoreUnavailable {
            path: root.clone(),
            reason: error.to_string(),
        })?;
        Ok(Store { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Loads every task file directly under `tasks/`.
    pub fn load(&self) -> Result<LoadReport, Error> {
        self.read_tasks(TASKS_DIR)
    }

    fn read_tasks(&self, relative_dir: &str) -> Result<LoadReport, Error> {
        let mut report = LoadReport::default();
        let dir = self.root.join(relative_dir);
        if !dir.is_dir() {
            return Ok(report);
        }
        let mut names = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type()?.is_file() && name.ends_with(".md") && !name.starts_with('.') {
                names.push(name);
            }
        }
        names.sort();
        for name in names {
            let file = format!("{relative_dir}/{name}");
            let parsed = fs::read(dir.join(&name))
                .map_err(|error| error.to_string())
                .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "UTF-8이 아님".to_string()))
                .and_then(|text| format::parse(&text))
                .and_then(format::Parsed::into_task);
            match parsed {
                Ok(task) => report.tasks.push(StoredTask { task, file }),
                Err(message) => {
                    report.problems.push(Problem {
                        kind: ProblemKind::Unreadable,
                        file,
                        message,
                    });
                }
            }
        }
        report.tasks.sort_by_key(|stored| stored.task.id);
        Ok(report)
    }

    /// Registers a task: assigns the number, the order, and the timestamps, then writes the file.
    pub fn add(&self, new: NewTask, now: Timestamp) -> Result<StoredTask, Error> {
        let title = new.validate()?;
        let status = new.status.unwrap_or(Status::Todo);
        let now = now.with_nanosecond(0).unwrap_or(now);

        let active = self.load()?.tasks;
        let trashed = self.read_tasks(TRASH_TASKS_DIR)?.tasks;
        let largest = active
            .iter()
            .chain(&trashed)
            .map(|stored| stored.task.id)
            .max()
            .unwrap_or(0);
        let id = largest + 1;

        let order = if status.is_finished() {
            None
        } else {
            Some(
                new.order
                    .unwrap_or_else(|| order::next_order(active.iter().map(|s| &s.task))),
            )
        };
        if let Some(wanted) = new.order {
            let occupied: Vec<(u32, u32)> = active
                .iter()
                .filter(|stored| !stored.task.status.is_finished())
                .filter_map(|stored| stored.task.order.map(|order| (stored.task.id, order)))
                .collect();
            // Later orders are written first so that an interrupted run leaves a gap, not a loss.
            for (moved_id, moved_order) in order::shift_plan(&occupied, id, wanted) {
                for stored in active.iter().filter(|stored| stored.task.id == moved_id) {
                    let mut moved = stored.clone();
                    moved.task.order = Some(moved_order);
                    moved.task.updated = now;
                    self.write(&moved)?;
                }
            }
        }

        let tasks_dir = self.root.join(TASKS_DIR);
        fs::create_dir_all(&tasks_dir)?;
        let mut name = slug::file_name(id, &title);
        let mut suffix = 2;
        while tasks_dir.join(&name).exists() {
            name = format!(
                "{}-{suffix}.md",
                slug::file_name(id, &title).trim_end_matches(".md")
            );
            suffix += 1;
        }

        let task = Task {
            id,
            title,
            detail: new.detail,
            status,
            order,
            due: new.due,
            links: Vec::new(),
            attachments: Vec::new(),
            source_text: None,
            created: now,
            updated: now,
            completed: (status == Status::Done).then_some(now),
            format_version: FORMAT_VERSION,
            extra: Default::default(),
        };
        let stored = StoredTask {
            task,
            file: format!("{TASKS_DIR}/{name}"),
        };
        self.write(&stored)?;
        Ok(stored)
    }

    /// Finds a task by number. Also returns the problems found while loading.
    pub fn get(&self, id: u32) -> Result<(StoredTask, Vec<Problem>), Error> {
        let report = self.load()?;
        let found = report.tasks.into_iter().find(|stored| stored.task.id == id);
        found
            .map(|stored| (stored, report.problems))
            .ok_or(Error::TaskNotFound(id))
    }

    fn write(&self, stored: &StoredTask) -> Result<bool, Error> {
        write_if_changed(
            &self.root.join(&stored.file),
            format::serialize(&stored.task).as_bytes(),
        )
    }
}

/// Writes `bytes` to `path` through a temporary file in the same folder, then renames it.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("path has no parent folder"))?;
    let mut temporary = tempfile::Builder::new()
        .prefix(".tooktak-")
        .tempfile_in(dir)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| Error::Io(error.error))?;
    Ok(())
}

/// Writes only when the content differs. Returns whether the file was written.
pub fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<bool, Error> {
    if fs::read(path).is_ok_and(|current| current == bytes) {
        return Ok(false);
    }
    write_atomic(path, bytes)?;
    Ok(true)
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
