//! One synchronization: list both sides, plan, transfer, reconcile, send what
//! reconciliation changed. See `research.md` R11 of feature 004.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use tooktak_core::reconcile::sha256_hex;
use tooktak_core::store::write_atomic;
use tooktak_core::syncplan::{self, Action, RemoteFile};
use tooktak_core::{Problem, Reconciled, Store, Timestamp};

use crate::record::{self, LastError, Record};
use crate::{Remote, SyncError};

#[derive(Debug, Default)]
pub struct Outcome {
    pub uploaded: usize,
    pub downloaded: usize,
    pub removed_local: usize,
    pub removed_remote: usize,
    /// Paths both sides changed: the remote content was fetched beside the local file.
    pub kept_both: usize,
    /// Files that could not be transferred. The rest was still processed.
    pub failed: usize,
    /// Local changes that are still not on the remote side.
    pub to_upload: usize,
    /// Local files that had to be read to know their hash.
    pub hashed: usize,
    /// The first reason a file failed.
    pub error: Option<SyncError>,
    pub reconciled: Vec<Reconciled>,
    pub problems: Vec<Problem>,
}

struct Run<'a> {
    store: &'a Store,
    remote: &'a mut dyn Remote,
    record: &'a mut Record,
    /// The remote files as this run knows them.
    view: Vec<RemoteFile>,
    failed: BTreeSet<String>,
    out: Outcome,
    now: Timestamp,
}

fn is_task_file(path: &str) -> bool {
    path.strip_prefix("tasks/")
        .is_some_and(|name| !name.contains('/') && name.ends_with(".md"))
}

/// Deletes folders that became empty, up to but not including the top folder.
fn prune(root: &Path, path: &str) {
    let mut dir = Path::new(path).parent();
    while let Some(relative) = dir.filter(|dir| dir.components().count() > 1) {
        if fs::remove_dir(root.join(relative)).is_err() {
            break;
        }
        dir = relative.parent();
    }
}

impl Run<'_> {
    fn root(&self) -> &Path {
        self.store.root()
    }

    fn see(&mut self, file: RemoteFile) {
        self.view.retain(|known| known.id != file.id);
        self.view.push(file);
    }

    fn save(&mut self, path: &str, bytes: &[u8]) -> Result<(), SyncError> {
        let full = self.root().join(path);
        if let Some(dir) = full.parent() {
            fs::create_dir_all(dir)?;
        }
        // The content arrives under a temporary name, so a transfer that stops halfway
        // leaves no file that reads as a task (FR-028).
        write_atomic(&full, bytes)?;
        Ok(())
    }

    fn keep_both(&mut self, path: &str, id: &str, side: &str) -> Result<(), SyncError> {
        let bytes = self.remote.download(id)?;
        let hash = sha256_hex(&bytes);
        self.save(side, &bytes)?;
        self.record.diverge(path, id, &hash);
        self.out.kept_both += 1;
        Ok(())
    }

    fn upload(&mut self, path: &str, replace: Option<syncplan::Base>) -> Result<(), SyncError> {
        let Ok(bytes) = fs::read(self.root().join(path)) else {
            return Ok(());
        };
        let hash = sha256_hex(&bytes);
        let mut target = None;
        if let Some(base) = replace {
            // The remote file may have changed since it was listed (FR-052).
            match self.remote.stat(&base.id)? {
                Some(current) if current == base.hash => target = Some(base.id),
                Some(current) if current == hash => {
                    self.record.settle(self.store.root(), path, &base.id, &hash);
                    return Ok(());
                }
                Some(current) => {
                    let side = syncplan::side_path(path, &current);
                    return self.keep_both(path, &base.id, &side);
                }
                None => {}
            }
        }
        let id = match target {
            Some(id) => {
                self.remote.update(&id, &bytes)?;
                self.view
                    .iter_mut()
                    .filter(|file| file.id == id)
                    .for_each(|file| file.hash = hash.clone());
                id
            }
            None => {
                let made = self.remote.create(path, &bytes)?;
                let id = made.id.clone();
                self.see(made);
                id
            }
        };
        self.record.settle(self.store.root(), path, &id, &hash);
        self.out.uploaded += 1;
        Ok(())
    }

    fn act(&mut self, action: &Action) -> Result<(), SyncError> {
        match action {
            Action::Upload { path, replace } => self.upload(path, replace.clone()),
            Action::Download { path, id, .. } => {
                let bytes = self.remote.download(id)?;
                self.save(path, &bytes)?;
                self.record
                    .settle(self.store.root(), path, id, &sha256_hex(&bytes));
                self.out.downloaded += 1;
                Ok(())
            }
            Action::KeepBoth { path, id, side, .. } => self.keep_both(path, id, side),
            Action::SideCopy { side, id, .. } => {
                let bytes = self.remote.download(id)?;
                self.save(side, &bytes)?;
                self.out.downloaded += 1;
                Ok(())
            }
            Action::RemoveLocal { path } => {
                if is_task_file(path) {
                    self.store.retire(path, self.now)?;
                } else {
                    match fs::remove_file(self.root().join(path)) {
                        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                            return Err(error.into());
                        }
                        _ => prune(self.root(), path),
                    }
                }
                self.record.files.remove(path);
                self.out.removed_local += 1;
                Ok(())
            }
            Action::RemoveRemote { path, id } => {
                self.remote.trash(id)?;
                self.view.retain(|file| &file.id != id);
                if self
                    .record
                    .files
                    .get(path)
                    .is_some_and(|file| &file.id == id)
                {
                    self.record.files.remove(path);
                }
                self.out.removed_remote += 1;
                Ok(())
            }
            Action::Adopt { path, id, hash } => {
                self.record.settle(self.store.root(), path, id, hash);
                Ok(())
            }
            Action::Forget { path } => {
                self.record.files.remove(path);
                Ok(())
            }
        }
    }

    /// Runs the actions one by one. A file that fails is counted and left for the next
    /// synchronization; the others go on (FR-053).
    fn run(&mut self, actions: &[Action]) {
        for action in actions {
            let key = match action {
                Action::SideCopy { id, .. } | Action::RemoveRemote { id, .. } => id.clone(),
                Action::Upload { path, .. }
                | Action::Download { path, .. }
                | Action::KeepBoth { path, .. }
                | Action::RemoveLocal { path }
                | Action::Adopt { path, .. }
                | Action::Forget { path } => path.clone(),
            };
            if self.failed.contains(&key) {
                continue;
            }
            if let Err(error) = self.act(action) {
                self.failed.insert(key);
                self.out.error.get_or_insert(error);
            }
        }
    }

    fn plan(&mut self) -> Result<syncplan::Plan, SyncError> {
        let scanned = record::scan_local(self.store.root(), self.record)?;
        self.out.hashed += scanned.hashed;
        Ok(syncplan::plan(
            &scanned.files,
            &self.view,
            &self.record.bases(),
        ))
    }
}

/// How many transfers and removals a plan holds, for `--dry-run`.
fn count(plan: &syncplan::Plan, out: &mut Outcome) {
    for action in plan.actions.iter().chain(&plan.after_reconcile) {
        match action {
            Action::Upload { .. } => out.uploaded += 1,
            Action::Download { .. } | Action::SideCopy { .. } => out.downloaded += 1,
            Action::KeepBoth { .. } => out.kept_both += 1,
            Action::RemoveLocal { .. } => out.removed_local += 1,
            Action::RemoveRemote { .. } => out.removed_remote += 1,
            Action::Adopt { .. } | Action::Forget { .. } => {}
        }
    }
}

fn stamp(now: Timestamp) -> String {
    now.to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// Notes a synchronization that could not start or finish.
pub fn note_error(record: &mut Record, error: &SyncError, now: Timestamp) {
    record.last_error = Some(LastError {
        kind: error.kind().to_string(),
        message: error.to_string(),
        at: stamp(now),
    });
}

/// Makes the store folder and the remote folder agree. With `dry_run` nothing changes and
/// the outcome holds what would be done.
pub fn sync(
    store: &Store,
    remote: &mut dyn Remote,
    record: &mut Record,
    now: Timestamp,
    dry_run: bool,
) -> Result<Outcome, SyncError> {
    let view = match remote.list() {
        Ok(files) => files,
        Err(error) => {
            if !dry_run {
                note_error(record, &error, now);
            }
            return Err(error);
        }
    };
    let mut run = Run {
        store,
        remote,
        record,
        view,
        failed: BTreeSet::new(),
        out: Outcome::default(),
        now,
    };
    let first = run.plan()?;
    if dry_run {
        count(&first, &mut run.out);
        return Ok(run.out);
    }
    run.run(&first.actions);

    // Reconciliation merges the copies that arrived and settles numbers and the trash.
    let report = store.load()?;
    run.out.reconciled = store.take_reconciled();
    run.out.problems = report.problems;

    // A duplicate remote file leaves once its content is in the store folder.
    run.run(&first.after_reconcile);
    let second = run.plan()?;
    run.run(&second.actions);

    let Run {
        mut out,
        failed,
        view,
        record,
        ..
    } = run;
    out.failed = failed.len();
    out.to_upload = record::to_upload(store.root(), record);
    record.pending = view
        .iter()
        .filter(|file| syncplan::in_scope(&file.path) && !store.root().join(&file.path).exists())
        .map(|file| file.path.clone())
        .collect();
    match &out.error {
        Some(error) => note_error(record, error, now),
        None => {
            record.last_sync = Some(stamp(now));
            record.last_error = None;
        }
    }
    Ok(out)
}
