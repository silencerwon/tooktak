//! Google Drive transport for Tooktak: sign-in, file transfer and the per-device record of
//! the last synchronization. What to transfer is decided by `tooktak_core::syncplan`.

pub mod dir;
pub mod drive;
pub mod error;
pub mod http;
pub mod record;
pub mod remote;
pub mod sync;

pub use error::SyncError;
pub use record::{Record, Status};
pub use remote::Remote;
pub use sync::{Outcome, sync};
