//! Reconciliation of a store that two devices changed apart. See `data-model.md` "정리" of
//! feature 004.
//!
//! Every choice here depends only on file content, never on the device, the clock, or the
//! order files are read in, so that two devices reach the same store from the same files.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;

use sha2::{Digest, Sha256};

use crate::model::Task;
use crate::store::{Store, TASKS_DIR, TRASH_TASKS_DIR, write_if_changed};
use crate::{Error, Timestamp, attach, conflicts, format};

/// One thing reconciliation did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reconciled {
    /// Another task keeps `prev_id`; this one got `id`.
    Renumbered {
        uid: String,
        title: String,
        prev_id: u32,
        id: u32,
    },
    /// Copies of one task became one. `files` are the copies kept in `conflicts/`.
    Merged {
        uid: String,
        id: u32,
        title: String,
        files: Vec<String>,
    },
    /// The task was edited after it was trashed elsewhere: it stays in the list.
    KeptAfterTrash { uid: String, id: u32, title: String },
    /// The task was trashed after it was edited elsewhere: it stays in the trash.
    TrashedAfterEdit { uid: String, id: u32, title: String },
}

impl Reconciled {
    /// The sentence that tells the user what happened.
    pub fn notice(&self) -> String {
        match self {
            Reconciled::Renumbered {
                title, prev_id, id, ..
            } => format!("번호가 겹쳐서 \"{title}\"의 번호를 {prev_id}에서 {id}(으)로 바꿈"),
            Reconciled::Merged {
                id, title, files, ..
            } => format!(
                "{id}번 \"{title}\"의 다른 사본 {}개를 충돌 보관함에 둠",
                files.len()
            ),
            Reconciled::KeptAfterTrash { id, title, .. } => {
                format!("{id}번 \"{title}\"은(는) 삭제한 뒤에 고친 내용이 있어서 목록에 남김")
            }
            Reconciled::TrashedAfterEdit { id, title, .. } => format!(
                "{id}번 \"{title}\"은(는) 고친 뒤에 삭제해서 휴지통에 둠, 고친 내용은 충돌 보관함에 둠"
            ),
        }
    }
}

/// Lowercase hex SHA-256.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// A complete task file. Files that miss the number or a timestamp are left to the load
/// that fills them; they take part from the next run on.
struct Entry {
    file: String,
    bytes: Vec<u8>,
    task: Task,
}

struct Folder {
    entries: Vec<Entry>,
    /// The largest number written in any parsable file of the folder.
    max_id: u32,
}

/// Orders the paths of copies: the first one is where the merged task stays. A copy that
/// synchronization put beside the original (`.sync-` in its name) never wins.
fn better_path(a: &str, b: &str) -> std::cmp::Ordering {
    let beside = |path: &str| path.contains(".sync-");
    beside(a).cmp(&beside(b)).then_with(|| a.cmp(b))
}

/// The task as written, without the time it was trashed.
fn untrashed(task: &Task) -> String {
    let mut task = task.clone();
    task.trashed = None;
    format::serialize(&task)
}

fn sorted_union(into: &mut Vec<u32>, more: impl IntoIterator<Item = u32>) {
    into.extend(more);
    into.sort_unstable();
    into.dedup();
}

impl Store {
    fn read_folder(&self, relative_dir: &str) -> Result<Folder, Error> {
        let mut folder = Folder {
            entries: Vec::new(),
            max_id: 0,
        };
        let dir = self.root.join(relative_dir);
        if !dir.is_dir() {
            return Ok(folder);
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
            let Ok(bytes) = fs::read(dir.join(&name)) else {
                continue;
            };
            let Some(parsed) = std::str::from_utf8(&bytes)
                .ok()
                .and_then(|text| format::parse(text).ok())
            else {
                continue;
            };
            folder.max_id = folder.max_id.max(parsed.id.unwrap_or(0));
            if let Ok(task) = parsed.into_task() {
                folder.entries.push(Entry {
                    file: format!("{relative_dir}/{name}"),
                    bytes,
                    task,
                });
            }
        }
        Ok(folder)
    }

    /// Takes a task file out of the list because the other side of a synchronization
    /// deleted it. When the task is somewhere else (moved to the trash or renamed there)
    /// the file is simply deleted; otherwise it goes to the trash, so that a deletion
    /// nobody explained can be undone.
    pub fn retire(&self, file: &str, now: Timestamp) -> Result<(), Error> {
        use chrono::Timelike;
        let path = self.root.join(file);
        let Ok(bytes) = fs::read(&path) else {
            return Ok(());
        };
        let task = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| format::parse(text).ok())
            .and_then(|parsed| parsed.into_task().ok());
        let Some(mut task) = task.filter(|_| file.starts_with("tasks/")) else {
            fs::remove_file(path)?;
            return Ok(());
        };
        for dir in [TASKS_DIR, TRASH_TASKS_DIR] {
            let elsewhere = self
                .read_folder(dir)?
                .entries
                .iter()
                .any(|entry| entry.file != file && entry.task.uid == task.uid);
            if elsewhere {
                fs::remove_file(path)?;
                return Ok(());
            }
        }
        task.trashed = Some(now.with_nanosecond(0).unwrap_or(now));
        let stored = crate::store::StoredTask {
            task,
            file: file.to_string(),
        };
        self.move_task(&stored, TRASH_TASKS_DIR)?;
        Ok(())
    }

    /// Makes the leading number of a task file name match the task's number.
    fn fix_name(&self, file: &str, id: u32) -> Result<String, Error> {
        let Some((dir, name)) = file.rsplit_once('/') else {
            return Ok(file.to_string());
        };
        let digits = name.chars().take_while(char::is_ascii_digit).count();
        let rest = &name[digits..];
        let matches = name[..digits].parse::<u32>().is_ok_and(|n| n == id);
        if digits < 4 || matches || !(rest.starts_with('-') || rest.starts_with('.')) {
            return Ok(file.to_string());
        }
        let stem = format!("{id:04}{}", rest.trim_end_matches(".md"));
        let mut candidate = format!("{stem}.md");
        let mut number = 2;
        while self.root.join(dir).join(&candidate).exists() {
            candidate = format!("{stem}-{number}.md");
            number += 1;
        }
        let renamed = format!("{dir}/{candidate}");
        fs::rename(self.root.join(file), self.root.join(&renamed))?;
        Ok(renamed)
    }

    /// Runs reconciliation until nothing is left to do and records what it did.
    pub fn reconcile(&self) -> Result<(), Error> {
        let mut events = Vec::new();
        // Each pass fixes one kind of overlap and reads the files again, because a fix can
        // uncover another overlap (merged copies may carry a number another task has).
        for _ in 0..32 {
            if !self.reconcile_pass(&mut events)? {
                break;
            }
        }
        self.log(events);
        Ok(())
    }

    fn reconcile_pass(&self, events: &mut Vec<Reconciled>) -> Result<bool, Error> {
        let mut live = self.read_folder(TASKS_DIR)?;
        let mut trash = self.read_folder(TRASH_TASKS_DIR)?;

        let mut changed = false;
        for (folder, in_trash) in [(&mut live, false), (&mut trash, true)] {
            let mut groups: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
            for entry in folder.entries.drain(..) {
                groups
                    .entry(entry.task.uid.clone())
                    .or_default()
                    .push(entry);
            }
            for (_, group) in groups {
                if group.len() > 1 {
                    self.merge_copies(group, in_trash, events)?;
                    changed = true;
                } else {
                    folder.entries.extend(group);
                }
            }
        }
        if changed {
            return Ok(true);
        }

        let trashed_uids: HashSet<&str> =
            trash.entries.iter().map(|e| e.task.uid.as_str()).collect();
        let both: Vec<String> = live
            .entries
            .iter()
            .filter(|entry| trashed_uids.contains(entry.task.uid.as_str()))
            .map(|entry| entry.task.uid.clone())
            .collect();
        for uid in &both {
            let kept = live
                .entries
                .iter()
                .find(|e| &e.task.uid == uid)
                .expect("listed");
            let gone = trash
                .entries
                .iter()
                .find(|e| &e.task.uid == uid)
                .expect("listed");
            self.settle_trash(kept, gone, events)?;
        }
        if !both.is_empty() {
            return Ok(true);
        }

        self.heal_attachments(&live, &trash)?;
        self.renumber(&live, &trash, events)
    }

    /// Step 2: several files of one task in one folder become one file.
    fn merge_copies(
        &self,
        mut group: Vec<Entry>,
        in_trash: bool,
        events: &mut Vec<Reconciled>,
    ) -> Result<(), Error> {
        group.sort_by(|a, b| better_path(&a.file, &b.file));
        let target = group[0].file.clone();

        // Copies with the same content are one copy. So are copies that differ only in the
        // number (one device has seen the renumbering, the other has not) or, in the trash,
        // in the time they were trashed. The larger number is the later one.
        let content = |task: &Task| {
            let mut task = task.clone();
            task.id = 0;
            task.prev_ids.clear();
            if in_trash {
                task.trashed = None;
            }
            format::serialize(&task)
        };
        let mut distinct: Vec<Entry> = Vec::new();
        let mut dropped: Vec<Entry> = Vec::new();
        for entry in group {
            let same = distinct.iter_mut().find(|kept| {
                kept.bytes == entry.bytes || content(&kept.task) == content(&entry.task)
            });
            match same {
                Some(kept) => {
                    let newer =
                        (entry.task.id, entry.task.trashed) > (kept.task.id, kept.task.trashed);
                    if newer {
                        dropped.push(std::mem::replace(kept, entry));
                    } else {
                        dropped.push(entry);
                    }
                }
                None => distinct.push(entry),
            }
        }

        let winner_index = (0..distinct.len())
            .max_by_key(|&index| {
                (
                    distinct[index].task.updated,
                    sha256_hex(&distinct[index].bytes),
                )
            })
            .expect("a group is never empty");
        let winner = distinct.swap_remove(winner_index);
        let losers = distinct;

        let mut merged = winner.task.clone();
        let mut links = BTreeSet::new();
        let mut attachments = BTreeSet::new();
        for copy in &dropped {
            let other_number = (copy.task.id != merged.id).then_some(copy.task.id);
            sorted_union(
                &mut merged.prev_ids,
                copy.task.prev_ids.iter().copied().chain(other_number),
            );
        }
        for loser in &losers {
            links.extend(
                loser
                    .task
                    .links
                    .iter()
                    .filter(|l| !merged.links.contains(l))
                    .cloned(),
            );
            attachments.extend(
                loser
                    .task
                    .attachments
                    .iter()
                    .filter(|a| !merged.attachments.contains(a))
                    .cloned(),
            );
            let other_number = (loser.task.id != merged.id).then_some(loser.task.id);
            sorted_union(
                &mut merged.prev_ids,
                loser.task.prev_ids.iter().copied().chain(other_number),
            );
        }
        merged.prev_ids.retain(|id| *id != merged.id);
        merged.links.extend(links);
        merged.attachments.extend(attachments);

        // Losing copies are saved first, so that nothing below can lose their content.
        let mut files = Vec::new();
        for loser in &losers {
            files.push(conflicts::save_copy(
                &self.root,
                &merged.uid,
                loser.task.updated,
                &loser.bytes,
            )?);
        }
        if winner.file != target {
            fs::rename(self.root.join(&winner.file), self.root.join(&target))?;
        }
        let content = if merged == winner.task {
            winner.bytes.clone()
        } else {
            format::serialize(&merged).into_bytes()
        };
        write_if_changed(&self.root.join(&target), &content)?;
        for file in losers.iter().chain(&dropped).map(|copy| &copy.file) {
            if *file != target && *file != winner.file {
                fs::remove_file(self.root.join(file))?;
            }
        }
        self.fix_name(&target, merged.id)?;

        if !files.is_empty() {
            events.push(Reconciled::Merged {
                uid: merged.uid,
                id: merged.id,
                title: merged.title,
                files,
            });
        }
        Ok(())
    }

    /// Step 3: one task is both in the list and in the trash; it stays in one place.
    fn settle_trash(
        &self,
        live: &Entry,
        trashed: &Entry,
        events: &mut Vec<Reconciled>,
    ) -> Result<(), Error> {
        let keep_live = trashed
            .task
            .trashed
            .is_none_or(|at: Timestamp| live.task.updated > at);
        let same = untrashed(&live.task) == untrashed(&trashed.task);
        let (kept, gone) = if keep_live {
            (live, trashed)
        } else {
            (trashed, live)
        };
        if !same {
            conflicts::save_copy(&self.root, &gone.task.uid, gone.task.updated, &gone.bytes)?;
        }
        fs::remove_file(self.root.join(&gone.file))?;
        let (uid, id, title) = (kept.task.uid.clone(), kept.task.id, kept.task.title.clone());
        if keep_live {
            events.push(Reconciled::KeptAfterTrash { uid, id, title });
        } else if !same {
            events.push(Reconciled::TrashedAfterEdit { uid, id, title });
        }
        Ok(())
    }

    /// Puts attachment files where their task is: back from the trash for listed tasks, into
    /// the trash for trashed ones. This also finishes an interrupted remove or restore.
    fn heal_attachments(&self, live: &Folder, trash: &Folder) -> Result<(), Error> {
        let files = |task: &Task| -> Vec<String> {
            task.attachments
                .iter()
                .chain(&task.source_text)
                .cloned()
                .collect()
        };
        let mut listed: HashSet<String> = HashSet::new();
        for entry in &live.entries {
            for path in files(&entry.task) {
                if let Some(trashed) = attach::trash_path(&path)
                    && !self.root.join(&path).exists()
                {
                    attach::move_file(&self.root, &trashed, &path)?;
                }
                listed.insert(path);
            }
        }
        for entry in &trash.entries {
            for path in files(&entry.task) {
                if let Some(trashed) = attach::trash_path(&path)
                    && !listed.contains(&path)
                {
                    attach::move_file(&self.root, &path, &trashed)?;
                }
            }
        }
        Ok(())
    }

    /// Step 4: tasks that share a number; the earliest keeps it.
    fn renumber(
        &self,
        live: &Folder,
        trash: &Folder,
        events: &mut Vec<Reconciled>,
    ) -> Result<bool, Error> {
        let mut by_id: BTreeMap<u32, Vec<&Entry>> = BTreeMap::new();
        for entry in live.entries.iter().chain(&trash.entries) {
            by_id.entry(entry.task.id).or_default().push(entry);
        }
        let age = |entry: &&Entry| (entry.task.created, entry.task.uid.clone());
        let mut losers: Vec<&Entry> = Vec::new();
        for group in by_id.values_mut().filter(|group| group.len() > 1) {
            group.sort_by_key(age);
            losers.extend(group.iter().skip(1));
        }
        if losers.is_empty() {
            return Ok(false);
        }
        losers.sort_by_key(age);

        let mut next = live.max_id.max(trash.max_id);
        for entry in losers {
            next += 1;
            let mut task = entry.task.clone();
            let prev_id = task.id;
            task.id = next;
            sorted_union(&mut task.prev_ids, [prev_id]);
            // Rename first: a run stopped between the two steps leaves one file, not two.
            let file = self.fix_name(&entry.file, next)?;
            write_if_changed(&self.root.join(&file), format::serialize(&task).as_bytes())?;
            events.push(Reconciled::Renumbered {
                uid: task.uid,
                title: task.title,
                prev_id,
                id: next,
            });
        }
        Ok(true)
    }
}

#[cfg(test)]
#[path = "reconcile_tests.rs"]
mod tests;
