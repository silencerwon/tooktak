//! What a synchronization has to do, decided from three file lists. See `research.md` R11
//! and `data-model.md` "동기화 계획" of feature 004.
//!
//! This module reads no file and calls no network: the transport gives it the local files,
//! the remote files and the hashes of the last synchronization, and carries out the plan.

use std::collections::{BTreeMap, BTreeSet};

/// The folders of a store that are synchronized, in the order they are sent.
pub const FOLDERS: [&str; 4] = ["attachments", "tasks", "trash", "conflicts"];

/// A file of the store folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalFile {
    pub path: String,
    pub hash: String,
}

/// A file of the remote folder. `created` only orders files that share a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFile {
    pub path: String,
    pub id: String,
    pub hash: String,
    pub created: String,
}

/// What the last synchronization left at a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    pub id: String,
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Send the local file. `replace` is the remote file it replaces and the hash that file
    /// is expected to still have; without it a new remote file is made.
    Upload { path: String, replace: Option<Base> },
    /// Fetch the remote file to `path`.
    Download {
        path: String,
        id: String,
        hash: String,
    },
    /// Both sides changed: keep the local file and fetch the remote one to `side`.
    KeepBoth {
        path: String,
        id: String,
        hash: String,
        side: String,
    },
    /// A second remote file with the name of another: fetch it to `side`.
    SideCopy {
        side: String,
        id: String,
        hash: String,
    },
    /// The remote side deleted the file.
    RemoveLocal { path: String },
    /// The local side deleted the file, or the remote file is a duplicate that was handled.
    RemoveRemote { path: String, id: String },
    /// Both sides have the same content but the record does not say so.
    Adopt {
        path: String,
        id: String,
        hash: String,
    },
    /// Both sides deleted the file.
    Forget { path: String },
}

impl Action {
    fn is_removal(&self) -> bool {
        matches!(
            self,
            Action::RemoveLocal { .. } | Action::RemoveRemote { .. } | Action::Forget { .. }
        )
    }

    fn sort_path(&self) -> &str {
        match self {
            Action::Upload { path, .. }
            | Action::Download { path, .. }
            | Action::KeepBoth { path, .. }
            | Action::RemoveLocal { path }
            | Action::RemoveRemote { path, .. }
            | Action::Adopt { path, .. }
            | Action::Forget { path } => path,
            Action::SideCopy { side, .. } => side,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// Transfers in the order `attachments/`, `tasks/`, `trash/`, `conflicts/`, then removals.
    pub actions: Vec<Action>,
    /// Removals of duplicate remote files, to run once their copies are safely in the store.
    pub after_reconcile: Vec<Action>,
}

/// True for paths that are synchronized: inside one of [`FOLDERS`], no part starting with a dot.
pub fn in_scope(path: &str) -> bool {
    let mut parts = path.split('/');
    let first = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    FOLDERS.contains(&first)
        && !rest.is_empty()
        && rest
            .iter()
            .all(|part| !part.is_empty() && !part.starts_with('.'))
}

/// Where the remote content goes when the local file stays: `<name>.sync-<hash 8><ext>`.
pub fn side_path(path: &str, hash: &str) -> String {
    let short = &hash[..hash.len().min(8)];
    let (dir, name) = match path.rsplit_once('/') {
        Some((dir, name)) => (Some(dir), name),
        None => (None, path),
    };
    let named = match name.rfind('.').filter(|&dot| dot > 0) {
        Some(dot) => format!("{}.sync-{short}{}", &name[..dot], &name[dot..]),
        None => format!("{name}.sync-{short}"),
    };
    match dir {
        Some(dir) => format!("{dir}/{named}"),
        None => named,
    }
}

fn folder_rank(path: &str) -> usize {
    let first = path.split('/').next().unwrap_or("");
    FOLDERS
        .iter()
        .position(|folder| *folder == first)
        .unwrap_or(FOLDERS.len())
}

pub fn plan(local: &[LocalFile], remote: &[RemoteFile], base: &BTreeMap<String, Base>) -> Plan {
    let mut plan = Plan::default();
    let local: BTreeMap<&str, &str> = local
        .iter()
        .filter(|file| in_scope(&file.path))
        .map(|file| (file.path.as_str(), file.hash.as_str()))
        .collect();

    // The earliest remote file of a path is the file of that path.
    let mut by_path: BTreeMap<&str, Vec<&RemoteFile>> = BTreeMap::new();
    for file in remote.iter().filter(|file| in_scope(&file.path)) {
        by_path.entry(&file.path).or_default().push(file);
    }
    let mut remote_at: BTreeMap<&str, &RemoteFile> = BTreeMap::new();
    for (path, mut files) in by_path {
        files.sort_by(|a, b| (&a.created, &a.id).cmp(&(&b.created, &b.id)));
        let first = files[0];
        remote_at.insert(path, first);
        for extra in &files[1..] {
            let side = side_path(path, &extra.hash);
            let have =
                extra.hash == first.hash || local.get(side.as_str()) == Some(&extra.hash.as_str());
            if !have {
                plan.actions.push(Action::SideCopy {
                    side,
                    id: extra.id.clone(),
                    hash: extra.hash.clone(),
                });
            }
            plan.after_reconcile.push(Action::RemoveRemote {
                path: path.to_string(),
                id: extra.id.clone(),
            });
        }
    }

    let paths: BTreeSet<&str> = local
        .keys()
        .copied()
        .chain(remote_at.keys().copied())
        .chain(
            base.keys()
                .map(String::as_str)
                .filter(|path| in_scope(path)),
        )
        .collect();
    for path in paths {
        let l = local.get(path).copied();
        let r = remote_at.get(path).copied();
        let b = base.get(path);
        let b_hash = b.map(|base| base.hash.as_str());
        let path = path.to_string();
        let action = match (l, r) {
            (None, None) => Some(Action::Forget { path }),
            (Some(l), Some(r)) if l == r.hash => (b
                != Some(&Base {
                    id: r.id.clone(),
                    hash: r.hash.clone(),
                }))
            .then(|| Action::Adopt {
                path,
                id: r.id.clone(),
                hash: r.hash.clone(),
            }),
            (Some(_), Some(r)) if b_hash == Some(r.hash.as_str()) => Some(Action::Upload {
                path,
                replace: Some(Base {
                    id: r.id.clone(),
                    hash: r.hash.clone(),
                }),
            }),
            (Some(l), Some(r)) if b_hash == Some(l) => Some(Action::Download {
                path,
                id: r.id.clone(),
                hash: r.hash.clone(),
            }),
            (Some(_), Some(r)) => Some(Action::KeepBoth {
                side: side_path(&path, &r.hash),
                path,
                id: r.id.clone(),
                hash: r.hash.clone(),
            }),
            // Deleted remotely and unchanged here: delete here too. Otherwise the local file
            // is new or changed, and it goes up again.
            (Some(l), None) if b_hash == Some(l) => Some(Action::RemoveLocal { path }),
            (Some(_), None) => Some(Action::Upload {
                path,
                replace: None,
            }),
            (None, Some(r)) if b_hash == Some(r.hash.as_str()) => Some(Action::RemoveRemote {
                path,
                id: r.id.clone(),
            }),
            (None, Some(r)) => Some(Action::Download {
                path,
                id: r.id.clone(),
                hash: r.hash.clone(),
            }),
        };
        plan.actions.extend(action);
    }

    plan.actions.sort_by(|a, b| {
        (a.is_removal(), folder_rank(a.sort_path()), a.sort_path()).cmp(&(
            b.is_removal(),
            folder_rank(b.sort_path()),
            b.sort_path(),
        ))
    });
    plan
}

#[cfg(test)]
#[path = "syncplan_tests.rs"]
mod tests;
