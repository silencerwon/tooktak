//! Errors of synchronization. See `data-model.md` "오류 종류" of feature 004.

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("저장 폴더가 Google Drive에 연결되어 있지 않음. `tooktak sync connect`로 연결함")]
    NotConnected,
    #[error("Google 로그인이 필요함: {0}. `tooktak sync connect`로 다시 연결함")]
    AuthRequired(String),
    #[error("Google Drive에 닿지 못함: {0}")]
    Offline(String),
    #[error("Google Drive 오류: {0}")]
    Drive(String),
    #[error("키체인을 쓸 수 없음: {0}")]
    Keychain(String),
    #[error(transparent)]
    Store(#[from] tooktak_core::Error),
    #[error("파일 오류: {0}")]
    Io(#[from] std::io::Error),
}

impl SyncError {
    /// Stable identifier used in JSON output and in the record.
    pub fn kind(&self) -> &'static str {
        match self {
            SyncError::NotConnected => "NotConnected",
            SyncError::AuthRequired(_) => "AuthRequired",
            SyncError::Offline(_) => "Offline",
            SyncError::Drive(_) => "DriveError",
            SyncError::Keychain(_) => "KeychainUnavailable",
            SyncError::Store(error) => error.kind(),
            SyncError::Io(_) => "Io",
        }
    }
}
