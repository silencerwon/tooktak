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
        uid: format!("00000000-0000-4000-8000-{id:012}"),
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
        prev_ids: Vec::new(),
        trashed: None,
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

fn titled(id: u32, title: &str, status: Status, due: Option<&str>) -> StoredTask {
    let mut task = stored(id, status, None, due);
    task.task.title = title.to_string();
    task
}

fn search(text: &str) -> Filter {
    Filter {
        search: Some(text.to_string()),
        ..Default::default()
    }
}

#[test]
fn search_matches_part_of_the_title() {
    let tasks = [
        titled(1, "관리비 납부", Status::Todo, None),
        titled(2, "치과 예약", Status::Todo, None),
        titled(3, "12월 관리비 정산", Status::Todo, None),
    ];
    assert_eq!(ids(select(&tasks, &search("관리비"), now())), [3, 1]);
    assert_eq!(
        ids(select(&tasks, &search("세금"), now())),
        Vec::<u32>::new()
    );
}

#[test]
fn search_ignores_case() {
    let tasks = [
        titled(1, "Review PR for Tooktak", Status::Todo, None),
        titled(2, "장보기", Status::Todo, None),
    ];
    assert_eq!(ids(select(&tasks, &search("tooktak"), now())), [1]);
    assert_eq!(ids(select(&tasks, &search("REVIEW pr"), now())), [1]);
}

#[test]
fn search_treats_nfc_and_nfd_as_the_same() {
    // "관리비" composed (NFC) and decomposed (NFD).
    let nfc = "\u{AD00}\u{B9AC}\u{BE44}";
    let nfd = "\u{1100}\u{116A}\u{11AB}\u{1105}\u{1175}\u{1107}\u{1175}";
    let tasks = [
        titled(1, &format!("{nfc} 납부"), Status::Todo, None),
        titled(2, &format!("{nfd} 정산"), Status::Todo, None),
    ];
    assert_eq!(ids(select(&tasks, &search(nfc), now())), [2, 1]);
    assert_eq!(ids(select(&tasks, &search(nfd), now())), [2, 1]);
}

#[test]
fn empty_search_is_no_condition() {
    let tasks = [
        titled(1, "A", Status::Todo, None),
        titled(2, "B", Status::Todo, None),
    ];
    assert_eq!(ids(select(&tasks, &search(""), now())), [2, 1]);
    assert_eq!(ids(select(&tasks, &search("  "), now())), [2, 1]);
}

#[test]
fn search_combines_with_status_and_due() {
    let tasks = [
        titled(1, "관리비 납부", Status::Todo, Some("2026-12-05")),
        titled(2, "관리비 정산", Status::Done, Some("2026-12-05")),
        titled(3, "관리비 문의", Status::Todo, Some("2026-12-20")),
        titled(4, "치과 예약", Status::Todo, Some("2026-12-05")),
    ];
    let filter = Filter {
        search: Some("관리비".to_string()),
        due: Some(DueFilter::Today),
        ..Default::default()
    };
    assert_eq!(ids(select(&tasks, &filter, now())), [1]);

    let filter = Filter {
        search: Some("관리비".to_string()),
        statuses: vec![Status::Done],
        ..Default::default()
    };
    assert_eq!(ids(select(&tasks, &filter, now())), [2]);
}

#[test]
fn a_task_without_a_due_date_or_a_finished_one_has_no_due_state() {
    assert_eq!(
        due_state(&stored(1, Status::Todo, None, None).task, now()),
        DueState::None
    );
    for status in [Status::Done, Status::Cancelled] {
        let task = stored(1, status, None, Some("2026-12-01")).task;
        assert_eq!(due_state(&task, now()), DueState::None);
    }
}

#[test]
fn a_date_is_overdue_from_the_next_day() {
    let state = |due| due_state(&stored(1, Status::Todo, None, Some(due)).task, now());
    assert_eq!(state("2026-12-04"), DueState::Overdue);
    assert_eq!(state("2026-12-05"), DueState::Today);
    assert_eq!(state("2026-12-06"), DueState::Later);
}

#[test]
fn a_time_today_is_today_until_it_passes() {
    let state = |due| due_state(&stored(1, Status::Doing, None, Some(due)).task, now());
    assert_eq!(state("2026-12-05T09:59:59+09:00"), DueState::Overdue);
    assert_eq!(state("2026-12-05T18:00:00+09:00"), DueState::Today);
    assert_eq!(state("2026-12-06T00:00:00+09:00"), DueState::Later);
    // The date is the one in the time zone of `now`: 16:00 UTC is the 6th in Seoul.
    assert_eq!(state("2026-12-05T16:00:00+00:00"), DueState::Later);
}

#[test]
fn finished_tasks_come_latest_first() {
    let at = |raw| parse_timestamp(raw);
    let mut tasks = vec![
        stored(1, Status::Done, None, None),
        stored(2, Status::Todo, None, None),
        stored(3, Status::Cancelled, None, None),
        stored(4, Status::Done, None, None),
    ];
    tasks[0].task.completed = at("2026-12-03T10:00:00+09:00");
    tasks[2].task.updated = at("2026-12-04T10:00:00+09:00").unwrap();
    tasks[3].task.completed = at("2026-12-05T09:00:00+09:00");
    let ids: Vec<u32> = finished(&tasks).iter().map(|s| s.task.id).collect();
    assert_eq!(ids, [4, 3, 1]);
}
