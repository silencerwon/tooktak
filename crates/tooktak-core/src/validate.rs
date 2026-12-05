//! Input validation. See `data-model.md` (Task.title, Task.status, Task.order, Task.due).

use chrono::NaiveDateTime;

use crate::model::{Due, Status, TITLE_MAX_CHARS};
use crate::query::DueFilter;
use crate::{Error, Timestamp};

/// Trims the title and checks its length.
pub fn title(raw: &str) -> Result<String, Error> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(Error::EmptyTitle);
    }
    if trimmed.chars().count() > TITLE_MAX_CHARS {
        return Err(Error::TitleTooLong);
    }
    Ok(trimmed.to_string())
}

pub fn order(value: u32) -> Result<u32, Error> {
    if value >= 1 {
        Ok(value)
    } else {
        Err(Error::InvalidOrder)
    }
}

/// Checks that a source link is an http or https address.
pub fn link(raw: &str) -> Result<String, Error> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"));
    match rest {
        Some(rest) if !rest.is_empty() => Ok(trimmed.to_string()),
        _ => Err(Error::InvalidLink(raw.to_string())),
    }
}

pub fn status(raw: &str) -> Result<Status, Error> {
    Status::parse(raw).ok_or_else(|| Error::InvalidStatus(raw.to_string()))
}

/// Parses a due date typed by the user. Times without an offset use the offset of `now`.
pub fn due(raw: &str, now: Timestamp) -> Result<Due, Error> {
    let text = raw.trim();
    let today = now.date_naive();
    match text {
        "today" => return Ok(Due::Date(today)),
        "tomorrow" => {
            return today
                .succ_opt()
                .map(Due::Date)
                .ok_or_else(|| Error::InvalidDue(raw.to_string()));
        }
        _ => {}
    }
    if let Some(parsed) = Due::parse_file(text) {
        return Ok(parsed);
    }
    for pattern in ["%Y-%m-%d %H:%M", "%Y-%m-%dT%H:%M"] {
        if let Ok(local) = NaiveDateTime::parse_from_str(text, pattern)
            && let Some(at) = local.and_local_timezone(*now.offset()).single()
        {
            return Ok(Due::DateTime(at));
        }
    }
    Err(Error::InvalidDue(raw.to_string()))
}

pub fn due_filter(raw: &str) -> Result<DueFilter, Error> {
    match raw.trim() {
        "today" => Ok(DueFilter::Today),
        "week" => Ok(DueFilter::Week),
        "overdue" => Ok(DueFilter::Overdue),
        _ => Err(Error::InvalidDue(raw.to_string())),
    }
}

#[cfg(test)]
#[path = "validate_tests.rs"]
mod tests;
