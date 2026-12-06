//! The per-device record of the last synchronization. See `data-model.md` "동기화 기록
//! (기기별)" of feature 004. It lives outside the store folder, is never synchronized, and
//! holds no token and no client value.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use std::{env, fs, io};

use serde::{Deserialize, Serialize};
use tooktak_core::reconcile::sha256_hex;
use tooktak_core::syncplan::{self, Base, LocalFile};
use tooktak_core::{Store, store::write_atomic};

/// Overrides the folder that holds the records (tests use it).
pub const STATE_DIR_ENV: &str = "TOOKTAK_STATE_DIR";

static STATE_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Fixes the record folder for this process. The first call wins.
pub fn set_state_dir(dir: PathBuf) {
    let _ = STATE_DIR.set(dir);
}

/// Size and modification time that no file has: the hash is computed again.
const NEVER: (u64, u64) = (u64::MAX, 0);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRecord {
    /// Remote file ID.
    pub id: String,
    /// Content hash both sides had at the last synchronization.
    pub hash: String,
    /// Size and modification time of the local file when `hash` was its hash.
    pub size: u64,
    pub mtime_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastError {
    pub kind: String,
    pub message: String,
    pub at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub store: String,
    pub folder_id: String,
    #[serde(default)]
    pub folder_name: String,
    #[serde(default)]
    pub last_sync: Option<String>,
    #[serde(default)]
    pub last_error: Option<LastError>,
    #[serde(default)]
    pub files: BTreeMap<String, FileRecord>,
    /// Remote files that are not in the store folder yet.
    #[serde(default)]
    pub pending: BTreeSet<String>,
}

fn absolute(root: &Path) -> PathBuf {
    fs::canonicalize(root)
        .or_else(|_| std::path::absolute(root))
        .unwrap_or_else(|_| root.to_path_buf())
}

/// The folder for per-device state: `~/Library/Application Support/tooktak`.
pub fn state_dir() -> PathBuf {
    if let Some(dir) = STATE_DIR.get() {
        return dir.clone();
    }
    if let Some(dir) = env::var_os(STATE_DIR_ENV).filter(|dir| !dir.is_empty()) {
        return PathBuf::from(dir);
    }
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join("Library/Application Support/tooktak")
}

/// The name of a store folder in the record folder and in the keychain.
pub fn store_key(root: &Path) -> String {
    let path = absolute(root);
    sha256_hex(path.to_string_lossy().as_bytes())[..16].to_string()
}

pub fn record_path(root: &Path) -> PathBuf {
    state_dir()
        .join("sync")
        .join(format!("{}.json", store_key(root)))
}

/// Size and modification time of a file.
pub fn stat(path: &Path) -> io::Result<(u64, u64)> {
    let meta = fs::metadata(path)?;
    let nanos = meta
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_nanos() as u64)
        .unwrap_or(0);
    Ok((meta.len(), nanos))
}

impl Record {
    pub fn new(root: &Path, folder_id: &str, folder_name: &str) -> Record {
        Record {
            store: absolute(root).to_string_lossy().into_owned(),
            folder_id: folder_id.to_string(),
            folder_name: folder_name.to_string(),
            ..Record::default()
        }
    }

    /// The record of a store folder. A missing or broken file is no record.
    pub fn load(root: &Path) -> Option<Record> {
        let text = fs::read_to_string(record_path(root)).ok()?;
        let record: Record = serde_json::from_str(&text).ok()?;
        (!record.folder_id.is_empty()).then_some(record)
    }

    pub fn save(&self, root: &Path) -> io::Result<()> {
        let path = record_path(root);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        write_atomic(&path, text.as_bytes()).map_err(io::Error::other)
    }

    pub fn delete(root: &Path) -> io::Result<()> {
        match fs::remove_file(record_path(root)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// The hashes of the last synchronization, as the plan wants them.
    pub fn bases(&self) -> BTreeMap<String, Base> {
        self.files
            .iter()
            .map(|(path, file)| {
                let base = Base {
                    id: file.id.clone(),
                    hash: file.hash.clone(),
                };
                (path.clone(), base)
            })
            .collect()
    }

    /// Notes that `path` has `hash` on both sides.
    pub fn settle(&mut self, root: &Path, path: &str, id: &str, hash: &str) {
        let (size, mtime_ns) = stat(&root.join(path)).unwrap_or(NEVER);
        self.files.insert(
            path.to_string(),
            FileRecord {
                id: id.to_string(),
                hash: hash.to_string(),
                size,
                mtime_ns,
            },
        );
    }

    /// Notes that the remote side has `hash` at `path` while the local file is different.
    pub fn diverge(&mut self, path: &str, id: &str, hash: &str) {
        self.files.insert(
            path.to_string(),
            FileRecord {
                id: id.to_string(),
                hash: hash.to_string(),
                size: NEVER.0,
                mtime_ns: NEVER.1,
            },
        );
    }
}

/// The synchronized files of a store folder with their hashes.
pub struct Scanned {
    pub files: Vec<LocalFile>,
    /// How many files had to be read to know their hash.
    pub hashed: usize,
}

fn walk(root: &Path, relative: &str, found: &mut Vec<String>) -> io::Result<()> {
    let entries = match fs::read_dir(root.join(relative)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = format!("{relative}/{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk(root, &path, found)?;
        } else if kind.is_file() {
            found.push(path);
        }
    }
    Ok(())
}

/// Lists the synchronized files. A file whose size and modification time are those of the
/// record is not read again (SC-012).
pub fn scan_local(root: &Path, record: &Record) -> io::Result<Scanned> {
    let mut paths = Vec::new();
    for folder in syncplan::FOLDERS {
        walk(root, folder, &mut paths)?;
    }
    paths.sort();
    let mut scanned = Scanned {
        files: Vec::new(),
        hashed: 0,
    };
    for path in paths {
        let full = root.join(&path);
        let known = record.files.get(&path).filter(|file| {
            stat(&full).is_ok_and(|now| now == (file.size, file.mtime_ns) && now != NEVER)
        });
        let hash = match known {
            Some(file) => file.hash.clone(),
            None => {
                let Ok(bytes) = fs::read(&full) else {
                    continue;
                };
                scanned.hashed += 1;
                sha256_hex(&bytes)
            }
        };
        scanned.files.push(LocalFile { path, hash });
    }
    Ok(scanned)
}

/// What `tooktak sync status` and the panel show. Computed without the network.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub connected: bool,
    pub last_sync: Option<String>,
    pub last_error: Option<LastError>,
    /// Local changes that are not on the remote side yet, deletions included.
    pub to_upload: usize,
    /// Remote attachment files that are not in the store folder yet.
    pub pending_attachments: usize,
    pub conflicts: usize,
}

/// Local changes the record does not have yet.
pub fn to_upload(root: &Path, record: &Record) -> usize {
    let Ok(scanned) = scan_local(root, record) else {
        return 0;
    };
    let local: BTreeMap<&str, &str> = scanned
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.hash.as_str()))
        .collect();
    let changed = local
        .iter()
        .filter(|(path, hash)| {
            record.files.get(**path).map(|file| file.hash.as_str()) != Some(**hash)
        })
        .count();
    let deleted = record
        .files
        .keys()
        .filter(|path| !local.contains_key(path.as_str()))
        .count();
    changed + deleted
}

pub fn status(store: &Store) -> Status {
    let root = store.root();
    let conflicts = store.conflict_count();
    let Some(record) = Record::load(root) else {
        return Status {
            conflicts,
            ..Status::default()
        };
    };
    Status {
        connected: true,
        to_upload: to_upload(root, &record),
        pending_attachments: record
            .pending
            .iter()
            .filter(|path| !root.join(path).exists())
            .count(),
        last_sync: record.last_sync,
        last_error: record.last_error,
        conflicts,
    }
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
