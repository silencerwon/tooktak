//! Removing, restoring, and purging tasks. See `research.md` R8 and `data-model.md` "저장 폴더".
//!
//! Each operation moves two things (the task file and the attachment folder) in an order
//! that lets the same command finish the job when it is run again after an interruption.

use std::fs;
use std::path::Path;

use crate::store::{LoadReport, Store, StoredTask, TASKS_DIR, TRASH_TASKS_DIR};
use crate::{Error, Problem, ProblemKind, attach};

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

/// Moves a folder. When the target already exists, its files are merged into it.
fn move_dir(from: &Path, to: &Path) -> Result<(), Error> {
    if !from.is_dir() {
        return Ok(());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    if !to.exists() {
        fs::rename(from, to)?;
        return Ok(());
    }
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        fs::rename(entry.path(), to.join(entry.file_name()))?;
    }
    fs::remove_dir(from)?;
    Ok(())
}

impl Store {
    fn move_task_file(&self, from: &str, to_dir: &str) -> Result<String, Error> {
        let target_dir = self.root.join(to_dir);
        fs::create_dir_all(&target_dir)?;
        let name = free_name(&target_dir, file_name(from));
        fs::rename(self.root.join(from), target_dir.join(&name))?;
        Ok(format!("{to_dir}/{name}"))
    }

    /// Lists the tasks in the trash.
    pub fn trashed(&self) -> Result<LoadReport, Error> {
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

    /// Moves a task and its attachments to the trash. The attachment folder moves first.
    pub fn remove(&self, id: u32) -> Result<StoredTask, Error> {
        let scan = self.scan()?;
        let stored = scan.locate(id)?.clone();
        self.persist(&scan)?;
        move_dir(
            &self.root.join(attach::dir(id)),
            &self.root.join(attach::TRASH_DIR).join(format!("{id:04}")),
        )?;
        let file = self.move_task_file(&stored.file, TRASH_TASKS_DIR)?;
        Ok(StoredTask {
            task: stored.task,
            file,
        })
    }

    /// Brings a task back from the trash unchanged. The task file moves first.
    pub fn restore(&self, id: u32) -> Result<StoredTask, Error> {
        let trashed_attachments = self.root.join(attach::TRASH_DIR).join(format!("{id:04}"));
        let restored = match self.find_trashed(id)? {
            Some(trashed) => {
                let file = self.move_task_file(&trashed.file, TASKS_DIR)?;
                StoredTask {
                    task: trashed.task,
                    file,
                }
            }
            // An earlier restore stopped after moving the task file: finish it.
            None if trashed_attachments.is_dir() => self.scan()?.locate(id)?.clone(),
            None => return Err(Error::TaskNotFound(id)),
        };
        move_dir(&trashed_attachments, &self.root.join(attach::dir(id)))?;
        Ok(restored)
    }

    /// Deletes a task in the trash for good. The attachment folder is deleted first.
    pub fn purge(&self, id: u32) -> Result<StoredTask, Error> {
        let trashed = self.find_trashed(id)?.ok_or(Error::TaskNotFound(id))?;
        let attachments = self.root.join(attach::TRASH_DIR).join(format!("{id:04}"));
        if attachments.is_dir() {
            fs::remove_dir_all(&attachments)?;
        }
        fs::remove_file(self.root.join(&trashed.file))?;
        Ok(trashed)
    }
}

#[cfg(test)]
#[path = "trash_tests.rs"]
mod tests;
