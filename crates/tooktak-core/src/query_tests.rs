use super::*;
use crate::model::{Due, FORMAT_VERSION, parse_timestamp};
use chrono::NaiveDate;

fn now() -> Timestamp {
    // Saturday.
    parse_timestamp("2026-12-05T10:00:00+09:00").unwrap()
}

fn stored(id: u32, status: Status, order: Option<u32>, due: Option<&str>) -> StoredTask {
    let task = Task {
        id,
        title: format!("t{id}"),
        detail: String::new(),
        status,
        order,
        due: due.map(|raw| Due::parse_file(raw).unwrap()),
        links: vec![],
        attachments: vec![],
        source_text: None,
        created: now(),
        updated: now(),
        completed: None,
        format_version: FORMAT_VERSION,
        extra: Default::default(),
    };
    StoredTask {
        task,
        file: format!("tasks/{id:04}.md"),
    }
}

fn ids(selected: Vec<&StoredTask>) -> Vec<u32> {
    selected.into_iter().map(|s| s.task.id).collect()
}

#[test]
fn default_list_shows_unfinished_tasks_by_order_then_number() {
    let tasks = [
        stored(1, Status::Todo, Some(3), None),
        stored(2, Status::Done, None, None),
        stored(3, Status::Doing, Some(1), None),
        stored(4, Status::Inbox, Some(3), None),
        stored(5, Status::Cancelled, None, None),
    ];
    assert_eq!(ids(select(&tasks, &Filter::default(), now())), [3, 1, 4]);
}

#[test]
fn status_filter_selects_only_those_statuses() {
    let tasks = [
        stored(1, Status::Todo, Some(1), None),
        stored(2, Status::Done, None, None),
        stored(3, Status::Done, None, None),
    ];
    let filter = Filter {
        statuses: vec![Status::Done],
        ..Default::default()
    };
    assert_eq!(ids(select(&tasks, &filter, now())), [3, 2]);
}

#[test]
fn all_shows_ordered_tasks_first_then_the_rest_by_newest_number() {
    let tasks = [
        stored(1, Status::Done, None, None),
        stored(2, Status::Todo, Some(2), None),
        stored(3, Status::Cancelled, None, None),
        stored(4, Status::Todo, Some(1), None),
    ];
    let filter = Filter {
        all: true,
        ..Default::default()
    };
    assert_eq!(ids(select(&tasks, &filter, now())), [4, 2, 3, 1]);
}

#[test]
fn due_filters_follow_the_data_model() {
    let tasks = [
        stored(1, Status::Todo, Some(1), Some("2026-12-04")), // overdue
        stored(2, Status::Todo, Some(2), Some("2026-12-05")), // today
        stored(3, Status::Todo, Some(3), Some("2026-12-06")), // Sunday, this week
        stored(4, Status::Todo, Some(4), Some("2026-12-07")), // next week
        stored(5, Status::Todo, Some(5), None),
        stored(6, Status::Todo, Some(6), Some("2026-12-05T09:00:00+09:00")), // earlier today
    ];
    let with = |due| Filter {
        due: Some(due),
        ..Default::default()
    };
    assert_eq!(
        ids(select(&tasks, &with(DueFilter::Overdue), now())),
        [1, 6]
    );
    assert_eq!(
        ids(select(&tasks, &with(DueFilter::Today), now())),
        [1, 2, 6]
    );
    assert_eq!(
        ids(select(&tasks, &with(DueFilter::Week), now())),
        [1, 2, 3, 6]
    );
}

#[test]
fn finished_tasks_are_never_overdue() {
    let done = stored(1, Status::Done, None, Some("2026-12-01"));
    let open = stored(2, Status::Todo, Some(1), Some("2026-12-01"));
    let today = stored(3, Status::Todo, Some(2), Some("2026-12-05"));
    assert!(!is_overdue(&done.task, now()));
    assert!(is_overdue(&open.task, now()));
    assert!(!is_overdue(&today.task, now()));
    let _ = NaiveDate::from_ymd_opt(2026, 12, 5);
}
