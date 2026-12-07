//! Filtering and sorting. See `data-model.md` "마감일".

use std::cmp::Ordering;

use chrono::{Datelike, Duration};
use unicode_normalization::UnicodeNormalization;

use crate::Timestamp;
use crate::model::{Due, Status, Task, end_of_day};
use crate::store::StoredTask;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DueFilter {
    Today,
    Week,
    Overdue,
}

#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub statuses: Vec<Status>,
    pub due: Option<DueFilter>,
    pub all: bool,
    /// Keeps only tasks whose title contains this text. See [`title_matcher`].
    pub search: Option<String>,
}

/// Text folded for title search: NFC, then lowercase.
fn folded(text: &str) -> String {
    text.nfc().collect::<String>().to_lowercase()
}

/// Returns a test for "the title contains `search`", ignoring case and Unicode normalization
/// form. A missing or blank search matches every title.
pub fn title_matcher(search: Option<&str>) -> impl Fn(&str) -> bool {
    let needle = search.map(str::trim).map(folded).filter(|n| !n.is_empty());
    move |title| {
        needle
            .as_deref()
            .is_none_or(|needle| folded(title).contains(needle))
    }
}

/// True when an unfinished task is past its deadline.
pub fn is_overdue(task: &Task, now: Timestamp) -> bool {
    !task.status.is_finished()
        && task
            .due
            .is_some_and(|due| due.deadline(*now.offset()) < now)
}

/// How the due date of a task stands against `now`. Screens show it; they do not work it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DueState {
    /// No due date, or the task is finished.
    None,
    Later,
    /// Not overdue, and due on the date of `now`.
    Today,
    Overdue,
}

pub fn due_state(task: &Task, now: Timestamp) -> DueState {
    let Some(due) = task.due.filter(|_| !task.status.is_finished()) else {
        return DueState::None;
    };
    if is_overdue(task, now) {
        return DueState::Overdue;
    }
    let date = match due {
        Due::Date(date) => date,
        Due::DateTime(at) => at.with_timezone(now.offset()).date_naive(),
    };
    if date == now.date_naive() {
        DueState::Today
    } else {
        DueState::Later
    }
}

/// The finished tasks, the one finished last first. A task without a completion time is
/// placed by its last change.
pub fn finished(tasks: &[StoredTask]) -> Vec<&StoredTask> {
    let ended = |stored: &StoredTask| stored.task.completed.unwrap_or(stored.task.updated);
    let mut selected: Vec<&StoredTask> = tasks
        .iter()
        .filter(|stored| stored.task.status.is_finished())
        .collect();
    selected.sort_by(|a, b| ended(b).cmp(&ended(a)).then(b.task.id.cmp(&a.task.id)));
    selected
}

/// Filters and sorts tasks for listing.
///
/// Tasks with an order come first: smaller order, then earlier creation time. The creation
/// time comes before the number because the number can change when two devices registered
/// the same one. Tasks created in the same second keep the order of their numbers. Tasks without an order
/// follow, newest number first.
pub fn select<'a>(tasks: &'a [StoredTask], filter: &Filter, now: Timestamp) -> Vec<&'a StoredTask> {
    let offset = *now.offset();
    let today_end = end_of_day(now.date_naive(), offset);
    let days_to_sunday = 6 - i64::from(now.weekday().num_days_from_monday());
    let week_end = today_end + Duration::days(days_to_sunday);

    let matches = title_matcher(filter.search.as_deref());

    let mut selected: Vec<&StoredTask> = tasks
        .iter()
        .filter(|stored| matches(&stored.task.title))
        .filter(|stored| {
            let task = &stored.task;
            if filter.statuses.is_empty() {
                filter.all || !task.status.is_finished()
            } else {
                filter.statuses.contains(&task.status)
            }
        })
        .filter(|stored| match filter.due {
            None => true,
            Some(kind) => stored.task.due.is_some_and(|due| {
                let deadline = due.deadline(offset);
                match kind {
                    DueFilter::Overdue => is_overdue(&stored.task, now),
                    DueFilter::Today => deadline <= today_end,
                    DueFilter::Week => deadline <= week_end,
                }
            }),
        })
        .collect();

    selected.sort_by(|a, b| match (a.task.order, b.task.order) {
        (Some(x), Some(y)) => x
            .cmp(&y)
            .then(a.task.created.cmp(&b.task.created))
            .then(a.task.id.cmp(&b.task.id))
            .then_with(|| a.task.uid.cmp(&b.task.uid)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => b.task.id.cmp(&a.task.id),
    });
    selected
}

#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;
