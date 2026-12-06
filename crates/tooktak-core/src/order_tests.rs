use super::*;
use crate::model::{FORMAT_VERSION, Status, parse_timestamp};

fn task(id: u32, status: Status, order: Option<u32>) -> Task {
    let at = parse_timestamp("2026-12-05T10:00:00+09:00").unwrap();
    Task {
        id,
        uid: format!("00000000-0000-4000-8000-{id:012}"),
        title: format!("t{id}"),
        detail: String::new(),
        status,
        order,
        due: None,
        links: vec![],
        attachments: vec![],
        source_text: None,
        created: at,
        updated: at,
        completed: None,
        prev_ids: Vec::new(),
        trashed: None,
        format_version: FORMAT_VERSION,
        extra: Default::default(),
    }
}

#[test]
fn next_order_is_one_when_nothing_is_unfinished() {
    assert_eq!(next_order(&[]), 1);
    assert_eq!(next_order(&[task(1, Status::Done, None)]), 1);
}

#[test]
fn next_order_follows_the_largest_unfinished_order() {
    let tasks = [
        task(1, Status::Todo, Some(1)),
        task(2, Status::Doing, Some(5)),
        task(3, Status::Done, Some(9)),
        task(4, Status::Inbox, None),
    ];
    assert_eq!(next_order(&tasks), 6);
}

#[test]
fn free_slot_needs_no_shift() {
    assert!(shift_plan(&[(1, 1), (2, 2)], 3, 5).is_empty());
}

#[test]
fn moving_to_front_shifts_the_run_up_to_the_vacated_slot() {
    // A=1, B=2, C=3; C moves to 1 -> A=2, B=3.
    assert_eq!(
        shift_plan(&[(1, 1), (2, 2), (3, 3)], 3, 1),
        vec![(2, 3), (1, 2)]
    );
}

#[test]
fn shift_stops_at_the_first_gap() {
    // Orders 1, 2, 5; a new task takes 1 -> 2, 3, 5.
    assert_eq!(
        shift_plan(&[(1, 1), (2, 2), (3, 5)], 9, 1),
        vec![(2, 3), (1, 2)]
    );
}

#[test]
fn tasks_sharing_an_order_move_together() {
    assert_eq!(
        shift_plan(&[(1, 1), (2, 1), (3, 2)], 9, 1),
        vec![(3, 3), (2, 2), (1, 2)]
    );
}

#[test]
fn keeping_the_same_order_changes_nothing() {
    assert!(shift_plan(&[(1, 1), (2, 2)], 2, 2).is_empty());
}

#[test]
fn every_task_at_a_shared_order_moves_back() {
    // Two devices left tasks 1 and 2 at order 1. Putting task 9 there moves both, and the
    // task that was at 2 moves on in turn.
    let occupied = [(1, 1), (2, 1), (3, 2), (4, 5)];
    assert_eq!(shift_plan(&occupied, 9, 1), [(3, 3), (2, 2), (1, 2)]);
}
