//! Connecting to Google Drive and synchronizing. See `contracts/mobile-api.md` "동기화".
//!
//! The access token arrives as an argument and lives only as long as the call: it is not
//! written to a file, a log or an error sentence.

use tooktak_core::ProblemKind;
use tooktak_drive::drive::Drive;
use tooktak_drive::record::{self, Record};
use tooktak_drive::{Remote, SyncError, sync};

use crate::error::without_command;
use crate::{MobileError, Tooktak, now};

/// Told how far a synchronization is: actions done, and actions in all.
#[uniffi::export(callback_interface)]
pub trait SyncProgress: Send + Sync {
    fn on_progress(&self, done: u32, total: u32);
}

#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct SyncStatus {
    pub connected: bool,
    pub last_sync: Option<String>,
    pub last_error: Option<String>,
    /// The last failure was a refused token: the user has to sign in again.
    pub needs_sign_in: bool,
    pub to_upload: u32,
    pub pending_attachments: u32,
    pub conflicts: u32,
    /// Task files that could not be read.
    pub unreadable: u32,
}

/// What one synchronization did.
#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct SyncReport {
    pub uploaded: u32,
    pub downloaded: u32,
    pub removed_local: u32,
    pub removed_remote: u32,
    pub kept_both: u32,
    pub failed: u32,
    /// What reconciliation did, as sentences for the user.
    pub notices: Vec<String>,
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

impl Tooktak {
    /// Synchronizes with `remote`. The record is saved after a failure too: it holds what
    /// did get through and why the rest did not.
    pub fn sync_with(
        &self,
        remote: &mut dyn Remote,
        progress: &dyn SyncProgress,
    ) -> Result<SyncReport, MobileError> {
        let root = self.store.root();
        let mut record = Record::load(&self.state, root).ok_or(SyncError::NotConnected)?;
        let mut tell = |done: usize, total: usize| progress.on_progress(count(done), count(total));
        let result = sync::sync_with(&self.store, remote, &mut record, now(), false, &mut tell);
        record.save(&self.state, root)?;
        let mut out = result?;
        let mut events = std::mem::take(&mut out.reconciled);
        events.extend(self.store.take_reconciled());
        Ok(SyncReport {
            uploaded: count(out.uploaded),
            downloaded: count(out.downloaded),
            removed_local: count(out.removed_local),
            removed_remote: count(out.removed_remote),
            kept_both: count(out.kept_both),
            failed: count(out.failed),
            notices: events.iter().map(|event| event.notice()).collect(),
        })
    }

    /// Notes which remote folder this store belongs to, then synchronizes for the first
    /// time. Connecting again to the same folder keeps what is known about it.
    pub fn connect_with(
        &self,
        folder_id: &str,
        folder_name: &str,
        remote: &mut dyn Remote,
        progress: &dyn SyncProgress,
    ) -> Result<SyncReport, MobileError> {
        let root = self.store.root();
        let record = Record::load(&self.state, root)
            .filter(|record| record.folder_id == folder_id)
            .unwrap_or_else(|| Record::new(root, folder_id, folder_name));
        record.save(&self.state, root)?;
        self.sync_with(remote, progress)
    }
}

#[uniffi::export]
impl Tooktak {
    /// Finds or makes the folder `folder_name` in the user's Drive and synchronizes. When
    /// the store is connected already this is `sync`.
    pub fn connect(
        &self,
        token: String,
        folder_name: String,
        progress: Box<dyn SyncProgress>,
    ) -> Result<SyncReport, MobileError> {
        if Record::load(&self.state, self.store.root()).is_some() {
            return self.sync(token, progress);
        }
        let (folder_id, _) = Drive::new(token.clone(), "").find_or_make_root(&folder_name)?;
        let mut drive = Drive::new(token, &folder_id);
        self.connect_with(&folder_id, &folder_name, &mut drive, progress.as_ref())
    }

    pub fn sync(
        &self,
        token: String,
        progress: Box<dyn SyncProgress>,
    ) -> Result<SyncReport, MobileError> {
        let record = Record::load(&self.state, self.store.root()).ok_or(SyncError::NotConnected)?;
        let mut drive = Drive::new(token, &record.folder_id);
        self.sync_with(&mut drive, progress.as_ref())
    }

    /// Forgets the connection. The store folder stays as it is.
    pub fn disconnect(&self) -> Result<(), MobileError> {
        Ok(Record::delete(&self.state, self.store.root())?)
    }

    /// Computed without the network.
    pub fn status(&self) -> SyncStatus {
        let status = record::status(&self.state, &self.store);
        let unreadable = self.store.load().map_or(0, |report| {
            report
                .problems
                .iter()
                .filter(|problem| problem.kind == ProblemKind::Unreadable)
                .count()
        });
        let error = status.last_error.as_ref();
        SyncStatus {
            connected: status.connected,
            last_sync: status.last_sync,
            needs_sign_in: error.is_some_and(|error| error.kind == "AuthRequired"),
            last_error: error.map(|error| without_command(&error.message)),
            to_upload: count(status.to_upload),
            pending_attachments: count(status.pending_attachments),
            conflicts: count(status.conflicts),
            unreadable: count(unreadable),
        }
    }
}
