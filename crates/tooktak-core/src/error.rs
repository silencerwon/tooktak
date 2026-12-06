//! Error and problem kinds. See `data-model.md`.

use std::path::PathBuf;

/// Errors returned by core operations.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("제목이 필요함")]
    EmptyTitle,
    #[error("제목은 200자 이하여야 함")]
    TitleTooLong,
    #[error(
        "상태 '{0}'은(는) 지정할 수 없음. 지정 가능한 값: inbox(미분류), todo(할 일), doing(진행 중), done(완료), cancelled(취소)"
    )]
    InvalidStatus(String),
    #[error("순서는 1 이상의 정수여야 함")]
    InvalidOrder,
    #[error("날짜 '{0}'을(를) 해석할 수 없음. 예: 2026-12-10, 2026-12-10 18:00, today, tomorrow")]
    InvalidDue(String),
    #[error("끝난 할 일에는 순서를 지정할 수 없음")]
    OrderOnFinished,
    #[error("원문 링크 '{0}'은(는) http:// 또는 https://로 시작해야 함")]
    InvalidLink(String),
    #[error("첨부할 파일을 찾을 수 없음: {0}")]
    AttachmentNotFound(PathBuf),
    #[error("번호 {0}인 할 일이 없음")]
    TaskNotFound(u32),
    #[error("번호 {0}인 할 일이 여러 개여서 처리할 수 없음")]
    DuplicateId(u32),
    #[error("{old}번은 {id}번 \"{title}\"(으)로 바뀜")]
    TaskRenumbered { old: u32, id: u32, title: String },
    #[error("충돌 보관함에 '{0}' 항목이 없음")]
    ConflictNotFound(String),
    #[error("저장 폴더를 쓸 수 없음: {path} ({reason})")]
    StoreUnavailable { path: PathBuf, reason: String },
    #[error("파일 오류: {0}")]
    Io(#[from] std::io::Error),
}

impl Error {
    /// Stable identifier used in JSON output.
    pub fn kind(&self) -> &'static str {
        match self {
            Error::EmptyTitle => "EmptyTitle",
            Error::TitleTooLong => "TitleTooLong",
            Error::InvalidStatus(_) => "InvalidStatus",
            Error::InvalidOrder => "InvalidOrder",
            Error::InvalidDue(_) => "InvalidDue",
            Error::OrderOnFinished => "OrderOnFinished",
            Error::InvalidLink(_) => "InvalidLink",
            Error::AttachmentNotFound(_) => "AttachmentNotFound",
            Error::TaskNotFound(_) => "TaskNotFound",
            Error::DuplicateId(_) => "DuplicateId",
            Error::TaskRenumbered { .. } => "TaskRenumbered",
            Error::ConflictNotFound(_) => "ConflictNotFound",
            Error::StoreUnavailable { .. } => "StoreUnavailable",
            Error::Io(_) => "Io",
        }
    }

    /// True when the error was caused by invalid user input (exit code 2).
    pub fn is_input_error(&self) -> bool {
        matches!(
            self,
            Error::EmptyTitle
                | Error::TitleTooLong
                | Error::InvalidStatus(_)
                | Error::InvalidOrder
                | Error::InvalidDue(_)
                | Error::OrderOnFinished
                | Error::InvalidLink(_)
                | Error::AttachmentNotFound(_)
        )
    }
}

/// Kinds of non-fatal problems found while loading a store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemKind {
    Unreadable,
    DuplicateId,
    MissingAttachment,
    NewerFormat,
}

impl ProblemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ProblemKind::Unreadable => "unreadable",
            ProblemKind::DuplicateId => "duplicate_id",
            ProblemKind::MissingAttachment => "missing_attachment",
            ProblemKind::NewerFormat => "newer_format",
        }
    }
}

/// A non-fatal problem tied to one file in the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub kind: ProblemKind,
    /// Path relative to the store root.
    pub file: String,
    pub message: String,
}
