//! Removing, restoring, and purging tasks. See `research.md` R8 and `data-model.md` "저장 폴더".
//!
//! Each operation moves the task file and its attachment files. Reconciliation puts
//! attachment files where their task is, so a run stopped halfway is finished by the next
//! command that loads the store.

use std::fs;
use std::path::Path;

use chrono::Timelike;

use crate::store::{LoadReport, Store, StoredTask, TASKS_DIR, TRASH_TASKS_DIR};
use crate::{Error, Problem, ProblemKind, Timestamp, attach};

fn file_name(relative: &str) -> &str {
    relative.rsplit('/').next().unwrap_or(relative)
}

/// A name in `dir` that is not taken: `name`, then `name-2`, `name-3`, ...
fn free_name(dir: &Path, name: &str) -> String {
    let stem = name.trim_end_matches(".md");
    let mut candidate = name.to_string();
    let mut number = 2;
    while dir.join(&candidate).exists() {
        candidate = format!("{stem}-{number}.md");
        number += 1;
    }
    candidate
}

fn attached(stored: &StoredTask) -> impl Iterator<Item = &String> {
    stored
        .task
        .attachments
        .iter()
        .chain(&stored.task.source_text)
}

impl Store {
    /// Writes the task into `to_dir` under a free name, then deletes the old file.
    pub(crate) fn move_task(&self, stored: &StoredTask, to_dir: &str) -> Result<StoredTask, Error> {
        let target_dir = self.root.join(to_dir);
        fs::create_dir_all(&target_dir)?;
        let name = free_name(&target_dir, file_name(&stored.file));
        let moved = StoredTask {
            task: stored.task.clone(),
            file: format!("{to_dir}/{name}"),
        };
        self.write(&moved)?;
        fs::remove_file(self.root.join(&stored.file))?;
        Ok(moved)
    }

    /// Lists the tasks in the trash.
    pub fn trashed(&self) -> Result<LoadReport, Error> {
        self.reconcile()?;
        let (parsed, mut problems) = self.read_parsed(TRASH_TASKS_DIR)?;
        let mut tasks = Vec::new();
        for (file, parsed) in parsed {
            match parsed.into_task() {
                Ok(task) => tasks.push(StoredTask { task, file }),
                Err(message) => problems.push(Problem {
                    kind: ProblemKind::Unreadable,
                    file,
                    message,
                }),
            }
        }
        tasks.sort_by_key(|stored| stored.task.id);
        Ok(LoadReport { tasks, problems })
    }

    fn find_trashed(&self, id: u32) -> Result<Option<StoredTask>, Error> {
        let mut tasks = self.trashed()?.tasks;
        Ok(tasks
            .iter()
            .position(|stored| stored.task.id == id)
            .map(|index| tasks.swap_remove(index)))
    }

    /// Moves a task and its attachments to the trash and records when.
    pub fn remove(&self, id: u32, now: Timestamp) -> Result<StoredTask, Error> {
        let scan = self.scan()?;
        let mut stored = scan.locate(id)?.clone();
        self.persist(&scan)?;
        for path in attached(&stored) {
            if let Some(trashed) = attach::trash_path(path) {
                attach::move_file(&self.root, path, &trashed)?;
            }
        }
        stored.task.trashed = Some(now.with_nanosecond(0).unwrap_or(now));
        self.move_task(&stored, TRASH_TASKS_DIR)
    }

    /// Brings a task back from the trash. Only the time it was trashed is dropped.
    pub fn restore(&self, id: u32) -> Result<StoredTask, Error> {
        // A file in `tasks/` that still says when it was trashed is a restore that stopped
        // after the task file moved. Loading drops the mark and brings the attachments back.
        let interrupted = self
            .read_parsed(TASKS_DIR)?
            .0
            .iter()
            .any(|(_, parsed)| parsed.id == Some(id) && parsed.trashed.is_some());
        let Some(mut trashed) = self.find_trashed(id)? else {
            let scan = self.scan()?;
            if !interrupted {
                return Err(scan.not_found(id));
            }
            let restored = scan.locate(id)?.clone();
            self.persist(&scan)?;
            return Ok(restored);
        };
        let file = trashed.file.clone();
        trashed.task.trashed = None;
        let restored = self.move_task(
            &StoredTask {
                task: trashed.task,
                file,
            },
            TASKS_DIR,
        )?;
        for path in attached(&restored) {
            if let Some(trashed) = attach::trash_path(path) {
                attach::move_file(&self.root, &trashed, path)?;
            }
        }
        Ok(restored)
    }

    /// Deletes a task in the trash for good, with its attachments and archived copies.
    pub fn purge(&self, id: u32) -> Result<StoredTask, Error> {
        let trashed = self.find_trashed(id)?.ok_or(Error::TaskNotFound(id))?;
        for path in attached(&trashed) {
            if let Some(in_trash) = attach::trash_path(path) {
                attach::remove(&self.root, &in_trash)?;
            }
        }
        self.drop_conflicts_of(&trashed.task.uid)?;
        fs::remove_file(self.root.join(&trashed.file))?;
        Ok(trashed)
    }
}

#[cfg(test)]
#[path = "trash_tests.rs"]
mod tests;
