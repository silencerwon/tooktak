//! The conflict archive: copies of a task that lost a merge. See `data-model.md`
//! "충돌 보관함" of feature 004.

use std::fs;
use std::path::Path;

use chrono::Utc;

use crate::model::Task;
use crate::reconcile::sha256_hex;
use crate::store::{Store, StoredTask, TASKS_DIR, write_if_changed};
use crate::{Error, Timestamp, format, slug};

pub(crate) const DIR: &str = "conflicts";

/// One archived copy.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    /// `<number>.<n>`, or `?<first 8 of uid>.<n>` when no task has this identifier.
    pub name: String,
    pub uid: String,
    /// Path relative to the store root.
    pub file: String,
    /// The archived copy.
    pub task: Task,
    /// The task as it is now, in the list or in the trash.
    pub current: Option<StoredTask>,
}

/// Saves `bytes` as a copy of the task `uid` and returns its relative path. The name comes
/// from the content, so two devices archiving the same copy write the same file.
pub(crate) fn save_copy(
    root: &Path,
    uid: &str,
    updated: Timestamp,
    bytes: &[u8],
) -> Result<String, Error> {
    let stamp = updated.with_timezone(&Utc).format("%Y%m%dT%H%M%SZ");
    let relative = format!("{DIR}/{uid}/{stamp}-{}.md", &sha256_hex(bytes)[..8]);
    let path = root.join(&relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    write_if_changed(&path, bytes)?;
    Ok(relative)
}

fn sorted_names(dir: &Path, want_dirs: bool) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| {
            entry
                .file_type()
                .is_ok_and(|kind| kind.is_dir() == want_dirs)
        })
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}

impl Store {
    /// Lists the archive, ordered by the number of the task each copy belongs to.
    pub fn conflicts(&self) -> Result<Vec<Conflict>, Error> {
        let scan = self.scan()?;
        self.persist(&scan)?;
        let mut current = scan.tasks;
        current.extend(self.trashed()?.tasks);

        let root = self.root.join(DIR);
        let mut found = Vec::new();
        for uid in sorted_names(&root, true) {
            let owner = current.iter().find(|stored| stored.task.uid == uid);
            let mut position = 0;
            for name in sorted_names(&root.join(&uid), false) {
                if !name.ends_with(".md") {
                    continue;
                }
                let file = format!("{DIR}/{uid}/{name}");
                let Some(task) = fs::read_to_string(self.root.join(&file))
                    .ok()
                    .and_then(|text| format::parse(&text).ok())
                    .and_then(|parsed| parsed.into_task().ok())
                else {
                    continue;
                };
                position += 1;
                let name = match owner {
                    Some(stored) => format!("{}.{position}", stored.task.id),
                    None => format!("?{}.{position}", crate::uid::short(&uid)),
                };
                found.push(Conflict {
                    name,
                    uid: uid.clone(),
                    file,
                    task,
                    current: owner.cloned(),
                });
            }
        }
        found.sort_by_key(|conflict| conflict.current.as_ref().map_or(u32::MAX, |s| s.task.id));
        Ok(found)
    }

    /// The number of archived copies. Reads folder listings only.
    pub fn conflict_count(&self) -> usize {
        let root = self.root.join(DIR);
        sorted_names(&root, true)
            .iter()
            .map(|uid| {
                sorted_names(&root.join(uid), false)
                    .iter()
                    .filter(|name| name.ends_with(".md"))
                    .count()
            })
            .sum()
    }

    /// Finds one archived copy by name.
    pub fn conflict(&self, name: &str) -> Result<Conflict, Error> {
        self.conflicts()?
            .into_iter()
            .find(|conflict| conflict.name == name.trim())
            .ok_or_else(|| Error::ConflictNotFound(name.trim().to_string()))
    }

    /// Makes an archived copy the task again. The task as it is now goes to the archive in
    /// its place. Returns the task and the name of the copy archived in exchange.
    pub fn restore_conflict(
        &self,
        name: &str,
        now: Timestamp,
    ) -> Result<(StoredTask, Option<String>), Error> {
        let conflict = self.conflict(name)?;
        let mut task = conflict.task.clone();
        task.updated = now.with_nanosecond_zero();

        let (file, archived) = match &conflict.current {
            Some(current) => {
                let bytes = fs::read(self.root.join(&current.file))?;
                let archived = save_copy(&self.root, &conflict.uid, current.task.updated, &bytes)?;
                let mut prev_ids = current.task.prev_ids.clone();
                prev_ids.extend(task.prev_ids.iter().copied());
                prev_ids.push(task.id);
                task.id = current.task.id;
                prev_ids.retain(|id| *id != task.id);
                prev_ids.sort_unstable();
                prev_ids.dedup();
                task.prev_ids = prev_ids;
                task.trashed = current.task.trashed;
                (current.file.clone(), Some(archived))
            }
            None => {
                // No task has this identifier any more: the copy becomes a listed task. It
                // keeps its number unless another task took it.
                let scan = self.scan()?;
                let mut taken = scan.tasks.iter().map(|s| s.task.id).collect::<Vec<_>>();
                taken.extend(self.trashed()?.tasks.iter().map(|s| s.task.id));
                if taken.contains(&task.id) {
                    task.prev_ids.push(task.id);
                    task.id = scan.next_id;
                }
                task.trashed = None;
                let dir = self.root.join(TASKS_DIR);
                fs::create_dir_all(&dir)?;
                let base = slug::file_name(task.id, &task.title);
                let mut candidate = base.clone();
                let mut number = 2;
                while dir.join(&candidate).exists() {
                    candidate = format!("{}-{number}.md", base.trim_end_matches(".md"));
                    number += 1;
                }
                (format!("{TASKS_DIR}/{candidate}"), None)
            }
        };
        let stored = StoredTask { task, file };
        self.write(&stored)?;
        if archived.as_deref() != Some(conflict.file.as_str()) {
            self.delete_copy(&conflict.file)?;
        }
        let exchanged = match archived {
            Some(file) => self
                .conflicts()?
                .into_iter()
                .find(|c| c.file == file)
                .map(|c| c.name),
            None => None,
        };
        Ok((stored, exchanged))
    }

    fn delete_copy(&self, file: &str) -> Result<(), Error> {
        let path = self.root.join(file);
        fs::remove_file(&path)?;
        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir(parent);
        }
        Ok(())
    }

    /// Deletes one archived copy.
    pub fn remove_conflict(&self, name: &str) -> Result<Conflict, Error> {
        let conflict = self.conflict(name)?;
        self.delete_copy(&conflict.file)?;
        Ok(conflict)
    }

    /// Deletes every archived copy and returns how many there were.
    pub fn remove_all_conflicts(&self) -> Result<usize, Error> {
        let all = self.conflicts()?;
        for conflict in &all {
            self.delete_copy(&conflict.file)?;
        }
        Ok(all.len())
    }

    /// Deletes the archive of one task. Used when the task is deleted for good.
    pub(crate) fn drop_conflicts_of(&self, uid: &str) -> Result<(), Error> {
        let dir = self.root.join(DIR).join(uid);
        if dir.is_dir() {
            fs::remove_dir_all(dir)?;
        }
        Ok(())
    }
}

/// The names of the fields in which an archived copy differs from the task as it is now.
pub fn differing(copy: &Task, current: &Task) -> Vec<&'static str> {
    let mut names = Vec::new();
    let mut check = |differs: bool, name: &'static str| {
        if differs {
            names.push(name);
        }
    };
    check(copy.title != current.title, "title");
    check(copy.status != current.status, "status");
    check(copy.order != current.order, "order");
    check(copy.due != current.due, "due");
    check(copy.completed != current.completed, "completed");
    check(copy.detail != current.detail, "detail");
    check(copy.links != current.links, "links");
    check(copy.attachments != current.attachments, "attachments");
    check(copy.source_text != current.source_text, "source_text");
    names
}

trait WholeSeconds {
    fn with_nanosecond_zero(self) -> Self;
}

impl WholeSeconds for Timestamp {
    fn with_nanosecond_zero(self) -> Self {
        use chrono::Timelike;
        self.with_nanosecond(0).unwrap_or(self)
    }
}

#[cfg(test)]
#[path = "conflicts_tests.rs"]
mod tests;
