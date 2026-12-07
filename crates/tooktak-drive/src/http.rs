//! What every request to Google shares: the one permission and the HTTP agent.
//!
//! Signing in is not here. Each platform gets its access token its own way and hands it to
//! [`crate::drive::Drive`].

use std::time::Duration;

use crate::SyncError;

/// The only permission Tooktak asks for: files the app itself made.
pub const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into()
}

/// A transport failure: the request never got an answer.
pub fn offline(error: ureq::Error) -> SyncError {
    SyncError::Offline(error.to_string())
}
