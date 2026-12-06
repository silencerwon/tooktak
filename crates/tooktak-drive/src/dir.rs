//! A remote folder that is a folder on this machine. It stands in for Google Drive when
//! the commands are tried or tested without an account: `sync connect --local-dir`.

use std::fs;
use std::path::{Path, PathBuf};

use tooktak_core::reconcile::sha256_hex;
use tooktak_core::store::write_atomic;
use tooktak_core::syncplan::RemoteFile;

use crate::{Remote, SyncError};

/// Marks a record whose remote folder is a local folder.
pub const PREFIX: &str = "dir:";

pub struct DirRemote {
    root: PathBuf,
}

impl DirRemote {
    pub fn new(root: impl Into<PathBuf>) -> DirRemote {
        DirRemote { root: root.into() }
    }

    fn walk(&self, dir: &Path, prefix: &str, into: &mut Vec<RemoteFile>) -> Result<(), SyncError> {
        for entry in fs::read_dir(dir).map_err(|error| SyncError::Offline(error.to_string()))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{prefix}{name}");
            if entry.file_type()?.is_dir() {
                self.walk(&entry.path(), &format!("{path}/"), into)?;
            } else {
                into.push(RemoteFile {
                    hash: sha256_hex(&fs::read(entry.path())?),
                    id: path.clone(),
                    path,
                    created: String::new(),
                });
            }
        }
        Ok(())
    }

    fn write(&self, path: &str, bytes: &[u8]) -> Result<String, SyncError> {
        let full = self.root.join(path);
        if let Some(dir) = full.parent() {
            fs::create_dir_all(dir)?;
        }
        write_atomic(&full, bytes)?;
        Ok(sha256_hex(bytes))
    }
}

impl Remote for DirRemote {
    fn list(&mut self) -> Result<Vec<RemoteFile>, SyncError> {
        let mut files = Vec::new();
        self.walk(&self.root, "", &mut files)?;
        Ok(files)
    }

    fn stat(&mut self, id: &str) -> Result<Option<String>, SyncError> {
        Ok(fs::read(self.root.join(id))
            .ok()
            .map(|bytes| sha256_hex(&bytes)))
    }

    fn download(&mut self, id: &str) -> Result<Vec<u8>, SyncError> {
        Ok(fs::read(self.root.join(id))?)
    }

    fn create(&mut self, path: &str, bytes: &[u8]) -> Result<RemoteFile, SyncError> {
        let hash = self.write(path, bytes)?;
        Ok(RemoteFile {
            path: path.to_string(),
            id: path.to_string(),
            hash,
            created: String::new(),
        })
    }

    fn update(&mut self, id: &str, bytes: &[u8]) -> Result<String, SyncError> {
        self.write(id, bytes)
    }

    fn trash(&mut self, id: &str) -> Result<(), SyncError> {
        match fs::remove_file(self.root.join(id)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }
}
