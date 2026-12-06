//! Task, status, and due date types. See `data-model.md`.

use chrono::{FixedOffset, NaiveDate, NaiveTime};
use serde_yaml_ng::Mapping;

use crate::Timestamp;

/// Current file format version.
pub const FORMAT_VERSION: u32 = 1;
/// Maximum title length in characters.
pub const TITLE_MAX_CHARS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Inbox,
    Todo,
    Doing,
    Done,
    Cancelled,
}

impl Status {
    pub const ALL: [Status; 5] = [
        Status::Inbox,
        Status::Todo,
        Status::Doing,
        Status::Done,
        Status::Cancelled,
    ];

    /// Value written to task files.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Inbox => "inbox",
            Status::Todo => "todo",
            Status::Doing => "doing",
            Status::Done => "done",
            Status::Cancelled => "cancelled",
        }
    }

    /// Korean display name.
    pub fn label(self) -> &'static str {
        match self {
            Status::Inbox => "미분류",
            Status::Todo => "할 일",
            Status::Doing => "진행 중",
            Status::Done => "완료",
            Status::Cancelled => "취소",
        }
    }

    pub fn is_finished(self) -> bool {
        matches!(self, Status::Done | Status::Cancelled)
    }

    /// Parses a file value or a Korean display name.
    pub fn parse(raw: &str) -> Option<Status> {
        let raw = raw.trim();
        Status::ALL
            .into_iter()
            .find(|s| s.as_str() == raw || s.label() == raw)
    }
}

/// What a status change does to the order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderEffect {
    Keep,
    Clear,
    MoveToEnd,
}

/// What a status change does to the completion time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletedEffect {
    Keep,
    Set,
    Clear,
}

/// The side effects of changing the status. See `data-model.md` "상태".
pub fn transition(from: Status, to: Status) -> (OrderEffect, CompletedEffect) {
    if from == to {
        return (OrderEffect::Keep, CompletedEffect::Keep);
    }
    let order = match (from.is_finished(), to.is_finished()) {
        (false, false) => OrderEffect::Keep,
        (_, true) => OrderEffect::Clear,
        (true, false) => OrderEffect::MoveToEnd,
    };
    let completed = if to == Status::Done {
        CompletedEffect::Set
    } else if from == Status::Done {
        CompletedEffect::Clear
    } else {
        CompletedEffect::Keep
    };
    (order, completed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    Date(NaiveDate),
    DateTime(Timestamp),
}

impl Due {
    /// The moment the task becomes overdue. A date-only due ends at 23:59:59 in `offset`.
    pub fn deadline(self, offset: FixedOffset) -> Timestamp {
        match self {
            Due::Date(date) => end_of_day(date, offset),
            Due::DateTime(at) => at,
        }
    }

    /// Value written to task files.
    pub fn to_file_string(self) -> String {
        match self {
            Due::Date(date) => date.format("%Y-%m-%d").to_string(),
            Due::DateTime(at) => format_timestamp(at),
        }
    }

    /// Parses a file value: `YYYY-MM-DD` or an RFC 3339 date-time.
    pub fn parse_file(raw: &str) -> Option<Due> {
        let raw = raw.trim();
        if let Ok(date) = NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
            return Some(Due::Date(date));
        }
        parse_timestamp(raw).map(Due::DateTime)
    }
}

/// 23:59:59 on `date` in `offset`.
pub fn end_of_day(date: NaiveDate, offset: FixedOffset) -> Timestamp {
    let time = NaiveTime::from_hms_opt(23, 59, 59).expect("valid time");
    date.and_time(time)
        .and_local_timezone(offset)
        .single()
        .expect("fixed offset is unambiguous")
}

pub fn format_timestamp(at: Timestamp) -> String {
    at.to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

pub fn parse_timestamp(raw: &str) -> Option<Timestamp> {
    chrono::DateTime::parse_from_rfc3339(raw.trim()).ok()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub id: u32,
    /// Identifier that never changes and is unique across devices. See `uid`.
    pub uid: String,
    pub title: String,
    /// Markdown body, preserved byte for byte.
    pub detail: String,
    pub status: Status,
    pub order: Option<u32>,
    pub due: Option<Due>,
    pub links: Vec<String>,
    /// Paths relative to the store root.
    pub attachments: Vec<String>,
    /// Path of the source text file, relative to the store root.
    pub source_text: Option<String>,
    pub created: Timestamp,
    pub updated: Timestamp,
    pub completed: Option<Timestamp>,
    /// Numbers this task had before it was renumbered, ascending, without repeats.
    pub prev_ids: Vec<u32>,
    /// When the task was moved to the trash. Present only while it is there.
    pub trashed: Option<Timestamp>,
    pub format_version: u32,
    /// Front matter keys Tooktak does not know, in original order.
    pub extra: Mapping,
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
