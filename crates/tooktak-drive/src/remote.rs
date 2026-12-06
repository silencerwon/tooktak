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
}
