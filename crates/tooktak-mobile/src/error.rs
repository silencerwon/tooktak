//! The six kinds of failure a screen tells apart. See `data-model.md` "MobileError" of
//! feature 005. The sentences are the ones the core and `tooktak-drive` wrote.

use tooktak_core::Error;
use tooktak_drive::SyncError;

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MobileError {
    /// The input did not pass validation.
    #[error("{text}")]
    Invalid { text: String },
    /// No task has that number.
    #[error("{text}")]
    NotFound { text: String },
    /// A request got no answer.
    #[error("{text}")]
    Offline { text: String },
    /// The access token was refused.
    #[error("{text}")]
    Auth { text: String },
    /// Drive answered with an error.
    #[error("{text}")]
    Remote { text: String },
    /// The store folder could not be read or written.
    #[error("{text}")]
    Io { text: String },
}

/// Sentences of `tooktak-drive` end with the command that fixes the problem on a Mac. A
/// phone has no such command, so the sentence ends before it.
pub(crate) fn without_command(sentence: &str) -> String {
    match sentence.split_once(". `tooktak") {
        Some((head, _)) => head.to_string(),
        None => sentence.to_string(),
    }
}

impl From<Error> for MobileError {
    fn from(error: Error) -> MobileError {
        let text = error.to_string();
        match error {
            Error::TaskNotFound(_) | Error::DuplicateId(_) | Error::TaskRenumbered { .. } => {
                MobileError::NotFound { text }
            }
            Error::AttachmentNotFound(_) | Error::InvalidLink(_) => MobileError::Invalid { text },
            error if error.is_input_error() => MobileError::Invalid { text },
            _ => MobileError::Io { text },
        }
    }
}

impl From<SyncError> for MobileError {
    fn from(error: SyncError) -> MobileError {
        let text = without_command(&error.to_string());
        match error {
            SyncError::NotConnected => MobileError::Invalid {
                text: "Google Drive에 연결되어 있지 않음".into(),
            },
            SyncError::AuthRequired(_) => MobileError::Auth { text },
            SyncError::Offline(_) => MobileError::Offline { text },
            SyncError::Drive(_) => MobileError::Remote { text },
            SyncError::Store(error) => error.into(),
            SyncError::Keychain(_) | SyncError::Io(_) => MobileError::Io { text },
        }
    }
}

impl From<std::io::Error> for MobileError {
    fn from(error: std::io::Error) -> MobileError {
        SyncError::from(error).into()
    }
}
