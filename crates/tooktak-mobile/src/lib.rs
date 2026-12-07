//! The one door a phone app uses to reach the Tooktak core. See `contracts/mobile-api.md`
//! of feature 005.
//!
//! Nothing here decides anything about tasks: arguments become core types, results are
//! carried back. Every function blocks the calling thread.

mod error;
mod filling;
mod syncing;
mod tasks;

use std::path::PathBuf;
use std::sync::Arc;

use chrono::Local;
use tooktak_core::{Store, Timestamp};

pub use error::MobileError;
pub use filling::{Draft, fill_parse, fill_prompt, resolve_date};
pub use syncing::{SyncProgress, SyncReport, SyncStatus};
pub use tasks::{Attachment, DueChange, DueState, TaskDetail, TaskInput, TaskRow, TaskStatus};

uniffi::setup_scaffolding!();

/// A store folder on this device and the folder for its sync record.
#[derive(uniffi::Object)]
pub struct Tooktak {
    pub(crate) store: Store,
    pub(crate) state: PathBuf,
}

/// The device's time with its offset.
pub(crate) fn now() -> Timestamp {
    Local::now().fixed_offset()
}

#[uniffi::export]
impl Tooktak {
    /// Opens the store folder, making it when it is not there. An app makes one of these.
    #[uniffi::constructor]
    pub fn open(store_dir: String, state_dir: String) -> Result<Arc<Tooktak>, MobileError> {
        Ok(Arc::new(Tooktak {
            store: Store::open_or_create(store_dir)?,
            state: PathBuf::from(state_dir),
        }))
    }
}
