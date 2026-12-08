//! The six kinds of failure a screen tells apart. See `data-model.md` "MobileError" of
//! feature 005. The sentences are the ones the core wrote; those of `tooktak-drive` are
//! made plain for a phone (`plain`).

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

/// The sentence a screen shows for a failure of synchronization. `tooktak-drive` adds what
/// the system or Drive reported ("io: failed to lookup address information"); that helps
/// at a terminal and tells nothing on a phone, so the sentence says what to do instead.
/// `kind` is `SyncError::kind`, `message` the sentence of `tooktak-drive`.
pub(crate) fn plain(kind: &str, message: &str) -> String {
    match kind {
        "Offline" => "Google Drive에 닿지 못함. 네트워크 연결을 확인함".into(),
        "DriveError" => {
            let code = message
                .split_once("HTTP ")
                .map(|(_, rest)| rest.chars().take_while(char::is_ascii_digit).collect())
                .filter(|code: &String| !code.is_empty());
            match code {
                Some(code) => format!(
                    "Google Drive가 요청을 처리하지 못함 (HTTP {code}). 잠시 뒤에 다시 시도함"
                ),
                None => "Google Drive가 요청을 처리하지 못함. 잠시 뒤에 다시 시도함".into(),
            }
        }
        "Io" | "KeychainUnavailable" => "기기의 파일을 읽거나 쓰지 못함".into(),
        _ => without_command(message),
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
        let text = plain(error.kind(), &error.to_string());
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

#[cfg(test)]
mod tests {
    use super::*;

    fn text(error: SyncError) -> String {
        MobileError::from(error).to_string()
    }

    #[test]
    fn a_failure_is_told_without_what_the_system_reported() {
        let lookup = "io: failed to lookup address information".to_string();
        assert_eq!(
            text(SyncError::Offline(lookup)),
            "Google Drive에 닿지 못함. 네트워크 연결을 확인함"
        );
        assert_eq!(
            text(SyncError::Drive("HTTP 503: backendError".into())),
            "Google Drive가 요청을 처리하지 못함 (HTTP 503). 잠시 뒤에 다시 시도함"
        );
        assert_eq!(
            text(SyncError::Drive("올릴 주소를 받지 못함".into())),
            "Google Drive가 요청을 처리하지 못함. 잠시 뒤에 다시 시도함"
        );
        assert_eq!(
            text(SyncError::Io(std::io::Error::other("os error 28"))),
            "기기의 파일을 읽거나 쓰지 못함"
        );
    }

    #[test]
    fn a_remembered_failure_reads_the_same() {
        assert_eq!(
            plain("Offline", "Google Drive에 닿지 못함: io: os error 103"),
            "Google Drive에 닿지 못함. 네트워크 연결을 확인함"
        );
        assert_eq!(
            plain("DriveError", "Google Drive 오류: HTTP 500: internal"),
            "Google Drive가 요청을 처리하지 못함 (HTTP 500). 잠시 뒤에 다시 시도함"
        );
        assert_eq!(
            plain(
                "AuthRequired",
                "Google 로그인이 필요함: 만료됨. `tooktak sync connect`로 다시 연결함"
            ),
            "Google 로그인이 필요함: 만료됨"
        );
    }
}
