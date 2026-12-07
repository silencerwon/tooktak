//! The remote folder as synchronization sees it. Google Drive implements it in `drive.rs`;
//! tests implement it in memory.

pub use tooktak_core::syncplan::RemoteFile;

use crate::SyncError;

pub trait Remote {
    /// Every file of the remote folder, with paths relative to it.
    fn list(&mut self) -> Result<Vec<RemoteFile>, SyncError>;
    /// The content hash the file has now, or `None` when it is gone.
    fn stat(&mut self, id: &str) -> Result<Option<String>, SyncError>;
    fn download(&mut self, id: &str) -> Result<Vec<u8>, SyncError>;
    /// Makes a new file at `path`, with the folders it needs.
    fn create(&mut self, path: &str, bytes: &[u8]) -> Result<RemoteFile, SyncError>;
    /// Replaces the content of a file. Returns the new content hash.
    fn update(&mut self, id: &str, bytes: &[u8]) -> Result<String, SyncError>;
    /// Moves a file to the remote trash.
    fn trash(&mut self, id: &str) -> Result<(), SyncError>;

    /// `create` for several files, one result per file in the same order. A remote that
    /// can send them at the same time does so; the default sends one after the other.
    fn create_many(&mut self, files: &[(String, Vec<u8>)]) -> Vec<Result<RemoteFile, SyncError>> {
        files
            .iter()
            .map(|(path, bytes)| self.create(path, bytes))
            .collect()
    }
    /// `download` for several files, one result per file in the same order.
    fn download_many(&mut self, ids: &[String]) -> Vec<Result<Vec<u8>, SyncError>> {
        ids.iter().map(|id| self.download(id)).collect()
    }
    /// `trash` for several files, one result per file in the same order.
    fn trash_many(&mut self, ids: &[String]) -> Vec<Result<(), SyncError>> {
        ids.iter().map(|id| self.trash(id)).collect()
    }
}
