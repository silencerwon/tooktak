//! Store folder access: loading, safe writes, number assignment. See `research.md` R5, R7, R8.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Timelike;

use crate::model::{CompletedEffect, Due, FORMAT_VERSION, OrderEffect, Status, Task, transition};
use crate::{
    Error, Problem, ProblemKind, Reconciled, Timestamp, attach, format, order, slug, uid, validate,
};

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

/// Input for registering a task.
#[derive(Debug, Clone, Default)]
pub struct NewTask {
    pub title: String,
    pub detail: String,
    pub status: Option<Status>,
    pub order: Option<u32>,
    pub due: Option<Due>,
    pub links: Vec<String>,
    /// Files to copy into the store.
    pub attach: Vec<PathBuf>,
    pub source_text: Option<String>,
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
        for link in &self.links {
            validate::link(link)?;
        }
        attach::check_sources(&self.attach)?;
        Ok(title)
    }
}

/// Changes to one task. A field left at its default is not changed.
#[derive(Debug, Clone, Default)]
pub struct TaskEdit {
    pub title: Option<String>,
    pub detail: Option<String>,
    pub status: Option<Status>,
    pub order: Option<u32>,
    /// `Some(None)` clears the due date.
    pub due: Option<Option<Due>>,
    pub add_links: Vec<String>,
    pub remove_links: Vec<String>,
    /// Files to copy into the store.
    pub attach: Vec<PathBuf>,
    /// File names of attachments to remove.
    pub detach: Vec<String>,
    /// `Some(None)` removes the source text.
    pub source_text: Option<Option<String>>,
}

impl TaskEdit {
    /// True when the edit asks for no change at all.
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.detail.is_none()
            && self.status.is_none()
            && self.order.is_none()
            && self.due.is_none()
            && self.add_links.is_empty()
            && self.remove_links.is_empty()
            && self.attach.is_empty()
            && self.detach.is_empty()
            && self.source_text.is_none()
    }
}

#[derive(Debug, Clone)]
pub struct Store {
    pub(crate) root: PathBuf,
    /// What reconciliation did since the last `take_reconciled`.
    log: Arc<Mutex<Vec<Reconciled>>>,
}

pub(crate) const TASKS_DIR: &str = "tasks";
pub(crate) const TRASH_TASKS_DIR: &str = "trash/tasks";

/// Parsed task files with their relative paths, and the files that could not be read.
pub(crate) type ParsedFiles = (Vec<(String, format::Parsed)>, Vec<Problem>);

/// The result of reading `tasks/` without writing anything.
pub(crate) struct Scan {
    pub tasks: Vec<StoredTask>,
    /// Tasks whose missing values were filled in memory and still have to be written.
    dirty: Vec<StoredTask>,
    pub problems: Vec<Problem>,
    /// The number the next new task gets.
    pub next_id: u32,
}

impl Scan {
    /// Finds the only task with this number.
    pub fn locate(&self, id: u32) -> Result<&StoredTask, Error> {
        let mut found = self.tasks.iter().filter(|stored| stored.task.id == id);
        match (found.next(), found.next()) {
            (Some(stored), None) => Ok(stored),
            (Some(_), Some(_)) => Err(Error::DuplicateId(id)),
            (None, _) => Err(self.not_found(id)),
        }
    }

    /// The error for a number no task has. When exactly one task had this number before it
    /// was renumbered, the error names its new number instead of acting on it.
    pub fn not_found(&self, id: u32) -> Error {
        let mut moved = self.renumbered_from(id);
        match (moved.next(), moved.next()) {
            (Some(task), None) => Error::TaskRenumbered {
                old: id,
                id: task.id,
                title: task.title.clone(),
            },
            _ => Error::TaskNotFound(id),
        }
    }

    /// Tasks that had this number before.
    pub fn renumbered_from(&self, id: u32) -> impl Iterator<Item = &Task> {
        self.tasks
            .iter()
            .map(|stored| &stored.task)
            .filter(move |task| task.prev_ids.contains(&id))
    }

    fn others(&self, id: u32) -> impl Iterator<Item = &Task> {
        self.tasks
            .iter()
            .map(|stored| &stored.task)
            .filter(move |task| task.id != id)
    }
}

fn whole_seconds(at: Timestamp) -> Timestamp {
    at.with_nanosecond(0).unwrap_or(at)
}

fn modified_at(path: &Path) -> Option<Timestamp> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    Some(whole_seconds(
        chrono::DateTime::<chrono::Local>::from(modified).fixed_offset(),
    ))
}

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
        Ok(Store::at(root))
    }

    /// Opens a store folder, creating it when missing.
    pub fn open_or_create(root: impl Into<PathBuf>) -> Result<Store, Error> {
        let root = root.into();
        fs::create_dir_all(root.join(TASKS_DIR)).map_err(|error| Error::StoreUnavailable {
            path: root.clone(),
            reason: error.to_string(),
        })?;
        Ok(Store::at(root))
    }

    fn at(root: PathBuf) -> Store {
        Store {
            root,
            log: Arc::default(),
        }
    }

    /// Returns what reconciliation did since the last call and forgets it.
    pub fn take_reconciled(&self) -> Vec<Reconciled> {
        std::mem::take(&mut self.log.lock().expect("the log is never poisoned"))
    }

    pub(crate) fn log(&self, events: Vec<Reconciled>) {
        self.log
            .lock()
            .expect("the log is never poisoned")
            .extend(events);
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Loads every task file directly under `tasks/`. Values missing from a file (number,
    /// format version, timestamps, order) are filled and written back to that file.
    pub fn load(&self) -> Result<LoadReport, Error> {
        let scan = self.scan()?;
        self.persist(&scan)?;
        Ok(LoadReport {
            tasks: scan.tasks,
            problems: scan.problems,
        })
    }

    /// Parses every `.md` file directly under `relative_dir`, in file name order.
    pub(crate) fn read_parsed(&self, relative_dir: &str) -> Result<ParsedFiles, Error> {
        let mut parsed = Vec::new();
        let mut problems = Vec::new();
        let dir = self.root.join(relative_dir);
        if !dir.is_dir() {
            return Ok((parsed, problems));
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
            let result = fs::read(dir.join(&name))
                .map_err(|error| error.to_string())
                .and_then(|bytes| String::from_utf8(bytes).map_err(|_| "UTF-8이 아님".to_string()))
                .and_then(|text| format::parse(&text));
            match result {
                Ok(task) => parsed.push((file, task)),
                Err(message) => problems.push(Problem {
                    kind: ProblemKind::Unreadable,
                    file,
                    message,
                }),
            }
        }
        Ok((parsed, problems))
    }

    /// Reads `tasks/` and fills missing values in memory. Writes nothing.
    pub(crate) fn scan(&self) -> Result<Scan, Error> {
        self.reconcile()?;
        let (parsed, mut problems) = self.read_parsed(TASKS_DIR)?;
        let (trashed, _) = self.read_parsed(TRASH_TASKS_DIR)?;

        let mut next_id = parsed
            .iter()
            .chain(&trashed)
            .filter_map(|(_, task)| task.id)
            .max()
            .unwrap_or(0)
            + 1;
        // Orders left on finished tasks do not count. See `data-model.md` "순서".
        let mut next_order = parsed
            .iter()
            .filter(|(_, task)| !task.status.is_finished())
            .filter_map(|(_, task)| task.order)
            .max()
            .map_or(1, |largest| largest + 1);

        let mut tasks = Vec::new();
        let mut dirty = Vec::new();
        for (file, parsed) in parsed {
            // A file without an identifier gets the derived one, and a `trashed` left on a
            // file that is not in the trash is dropped.
            let mut filled =
                parsed.version.is_none() || parsed.uid.is_none() || parsed.trashed.is_some();
            let uid = parsed.effective_uid();
            let id = parsed.id.unwrap_or_else(|| {
                filled = true;
                next_id += 1;
                next_id - 1
            });
            let order = if parsed.order.is_none() && !parsed.status.is_finished() {
                filled = true;
                next_order += 1;
                Some(next_order - 1)
            } else {
                parsed.order
            };
            let (created, updated) = match (parsed.created, parsed.updated) {
                (Some(created), Some(updated)) => (created, updated),
                (created, updated) => {
                    filled = true;
                    let stamp = modified_at(&self.root.join(&file)).ok_or_else(|| {
                        io::Error::other(format!("{file}의 수정 시각을 읽을 수 없음"))
                    })?;
                    (created.unwrap_or(stamp), updated.unwrap_or(stamp))
                }
            };
            let version = parsed.version.unwrap_or(FORMAT_VERSION);
            if version > FORMAT_VERSION {
                problems.push(Problem {
                    kind: ProblemKind::NewerFormat,
                    file: file.clone(),
                    message: format!(
                        "포맷 버전 {version}의 파일이어서 아는 항목만 읽음 (지원 버전 {FORMAT_VERSION})"
                    ),
                });
            }
            for path in parsed.attachments.iter().chain(&parsed.source_text) {
                if !attach::exists(&self.root, path) {
                    problems.push(Problem {
                        kind: ProblemKind::MissingAttachment,
                        file: file.clone(),
                        message: format!("첨부 파일이 없음: {path}"),
                    });
                }
            }
            let stored = StoredTask {
                task: Task {
                    id,
                    uid,
                    title: parsed.title,
                    detail: parsed.detail,
                    status: parsed.status,
                    order,
                    due: parsed.due,
                    links: parsed.links,
                    attachments: parsed.attachments,
                    source_text: parsed.source_text,
                    created,
                    updated,
                    completed: parsed.completed,
                    prev_ids: parsed.prev_ids,
                    trashed: None,
                    format_version: version,
                    extra: parsed.extra,
                },
                file,
            };
            if filled {
                dirty.push(stored.clone());
            }
            tasks.push(stored);
        }

        let mut counts: HashMap<u32, usize> = HashMap::new();
        for stored in &tasks {
            *counts.entry(stored.task.id).or_default() += 1;
        }
        for stored in tasks.iter().filter(|stored| counts[&stored.task.id] > 1) {
            problems.push(Problem {
                kind: ProblemKind::DuplicateId,
                file: stored.file.clone(),
                message: format!("번호 {}인 할 일이 여러 개임", stored.task.id),
            });
        }

        tasks.sort_by_key(|stored| stored.task.id);
        Ok(Scan {
            tasks,
            dirty,
            problems,
            next_id,
        })
    }

    /// Writes the values `scan` filled in. Call only after the command's input is validated.
    pub(crate) fn persist(&self, scan: &Scan) -> Result<(), Error> {
        for stored in &scan.dirty {
            self.write(stored)?;
        }
        Ok(())
    }

    /// Moves the tasks in the way of `wanted` back by one. Later orders are written first so
    /// that an interrupted run leaves a gap, not two tasks swapped halfway.
    fn make_room(&self, scan: &Scan, id: u32, wanted: u32, now: Timestamp) -> Result<(), Error> {
        let occupied: Vec<(u32, u32)> = scan
            .others(id)
            .filter(|task| !task.status.is_finished())
            .filter_map(|task| task.order.map(|order| (task.id, order)))
            .collect();
        for (moved_id, moved_order) in order::shift_plan(&occupied, id, wanted) {
            for stored in scan.tasks.iter().filter(|s| s.task.id == moved_id) {
                let mut moved = stored.clone();
                moved.task.order = Some(moved_order);
                moved.task.updated = now;
                self.write(&moved)?;
            }
        }
        Ok(())
    }

    /// Registers a task: assigns the number, the order, and the timestamps, then writes the file.
    pub fn add(&self, new: NewTask, now: Timestamp) -> Result<StoredTask, Error> {
        let title = new.validate()?;
        let status = new.status.unwrap_or(Status::Todo);
        let now = whole_seconds(now);

        let scan = self.scan()?;
        self.persist(&scan)?;
        let id = scan.next_id;

        let order = if status.is_finished() {
            None
        } else {
            Some(
                new.order
                    .unwrap_or_else(|| order::next_order(scan.others(id))),
            )
        };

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

        let uid = uid::random();
        let attach_dir = format!("{}/{id:04}-{}", attach::DIR, uid::short(&uid));
        let mut links: Vec<String> = Vec::new();
        for link in &new.links {
            let link = validate::link(link)?;
            if !links.contains(&link) {
                links.push(link);
            }
        }
        // Attachments are written before the task file so that the file never points nowhere.
        let attachments = attach::copy_in(&self.root, &attach_dir, &new.attach, &[])?;
        let source_text = match &new.source_text {
            Some(text) => {
                let path = attach::source_path(&attach_dir);
                attach::write_source(&self.root, &path, text)?;
                Some(path)
            }
            None => None,
        };
        if let Some(wanted) = new.order {
            self.make_room(&scan, id, wanted, now)?;
        }

        let task = Task {
            id,
            uid,
            title,
            detail: new.detail,
            status,
            order,
            due: new.due,
            links,
            attachments,
            source_text,
            created: now,
            updated: now,
            completed: (status == Status::Done).then_some(now),
            prev_ids: Vec::new(),
            trashed: None,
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
        let scan = self.scan()?;
        let found = scan
            .tasks
            .iter()
            .find(|stored| stored.task.id == id)
            .cloned()
            .ok_or_else(|| scan.not_found(id))?;
        self.persist(&scan)?;
        Ok((found, scan.problems))
    }

    /// Changes a task. Nothing is written when the input is invalid or changes nothing.
    pub fn edit(&self, id: u32, edit: TaskEdit, now: Timestamp) -> Result<StoredTask, Error> {
        let now = whole_seconds(now);
        let scan = self.scan()?;
        let current = scan.locate(id)?;

        let title = edit.title.as_deref().map(validate::title).transpose()?;
        if let Some(order) = edit.order {
            validate::order(order)?;
        }
        let status = edit.status.unwrap_or(current.task.status);
        if edit.order.is_some() && status.is_finished() {
            return Err(Error::OrderOnFinished);
        }
        let add_links = edit
            .add_links
            .iter()
            .map(|link| validate::link(link))
            .collect::<Result<Vec<_>, _>>()?;
        attach::check_sources(&edit.attach)?;
        let mut detached = Vec::new();
        for name in &edit.detach {
            let wanted = slug::nfc(name);
            let path = current
                .task
                .attachments
                .iter()
                .find(|path| attach::file_name(path) == wanted)
                .ok_or_else(|| Error::AttachmentNotFound(PathBuf::from(name)))?;
            detached.push(path.clone());
        }
        self.persist(&scan)?;

        let mut task = current.task.clone();
        if let Some(title) = title {
            task.title = title;
        }
        if let Some(detail) = edit.detail {
            task.detail = detail;
        }
        if let Some(due) = edit.due {
            task.due = due;
        }
        let (order_effect, completed_effect) = transition(task.status, status);
        task.status = status;
        task.order = match order_effect {
            OrderEffect::Clear => None,
            OrderEffect::MoveToEnd => Some(
                edit.order
                    .unwrap_or_else(|| order::next_order(scan.others(id))),
            ),
            OrderEffect::Keep => edit.order.or(task.order),
        };
        match completed_effect {
            CompletedEffect::Set => task.completed = Some(now),
            CompletedEffect::Clear => task.completed = None,
            CompletedEffect::Keep => {}
        }
        for link in add_links {
            if !task.links.contains(&link) {
                task.links.push(link);
            }
        }
        let remove_links: Vec<&str> = edit.remove_links.iter().map(|link| link.trim()).collect();
        task.links
            .retain(|link| !remove_links.contains(&link.as_str()));
        task.attachments.retain(|path| !detached.contains(path));

        // New files are written before the task file and old files are deleted after it, so
        // that an interrupted run leaves a stray file at worst, never a dangling reference.
        let attach_dir = attach::dir_of(&task);
        let added = attach::copy_in(&self.root, &attach_dir, &edit.attach, &task.attachments)?;
        task.attachments.extend(added);
        let mut source_changed = false;
        let mut removed_source = None;
        match edit.source_text {
            Some(Some(text)) => {
                let path = task
                    .source_text
                    .clone()
                    .unwrap_or_else(|| attach::source_path(&attach_dir));
                source_changed = attach::write_source(&self.root, &path, &text)?;
                task.source_text = Some(path);
            }
            Some(None) => removed_source = task.source_text.take(),
            None => {}
        }

        if task == current.task && !source_changed {
            return Ok(current.clone());
        }
        task.updated = now;
        if let Some(wanted) = task.order
            && task.order != current.task.order
        {
            self.make_room(&scan, id, wanted, now)?;
        }
        let stored = StoredTask {
            task,
            file: current.file.clone(),
        };
        self.write(&stored)?;
        for path in detached.iter().chain(&removed_source) {
            attach::remove(&self.root, path)?;
        }
        Ok(stored)
    }

    /// Other tasks that had this number before they were renumbered, as `(number, title)`.
    pub fn renumbered_from(&self, id: u32) -> Result<Vec<(u32, String)>, Error> {
        let scan = self.scan()?;
        Ok(scan
            .renumbered_from(id)
            .map(|task| (task.id, task.title.clone()))
            .collect())
    }

    pub(crate) fn write(&self, stored: &StoredTask) -> Result<bool, Error> {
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

#[cfg(test)]
#[path = "edit_tests.rs"]
mod edit_tests;
