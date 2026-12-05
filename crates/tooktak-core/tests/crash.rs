//! SC-007: killing the program while it saves never leaves a damaged task file.
//! Run with `cargo test --release -- --ignored`.
//!
//! The parent test starts this same test binary as a child that edits tasks in a loop,
//! kills it after a varying delay, and then checks every task file.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use tooktak_core::model::parse_timestamp;
use tooktak_core::{NewTask, Status, Store, TaskEdit, Timestamp};

const STORE_VARIABLE: &str = "TOOKTAK_CRASH_TEST_STORE";
const TASKS: u32 = 8;
const ROUNDS: u64 = 100;

fn now() -> Timestamp {
    parse_timestamp("2026-12-05T10:00:00+09:00").unwrap()
}

/// The child: edits tasks until it is killed. Does nothing when run on its own.
#[test]
#[ignore = "helper process of killing_the_writer_never_damages_a_file"]
fn crash_test_writer() {
    let Some(root) = std::env::var_os(STORE_VARIABLE) else {
        return;
    };
    let store = Store::open(PathBuf::from(root)).unwrap();
    let detail = "긴 상세 내용 한 줄\n".repeat(2000);
    let mut round = 0u32;
    loop {
        let id = round % TASKS + 1;
        let edit = match round % 4 {
            0 => TaskEdit {
                order: Some(1),
                ..Default::default()
            },
            1 => TaskEdit {
                detail: Some(format!("{round}\n{detail}")),
                ..Default::default()
            },
            2 => TaskEdit {
                status: Some(Status::Done),
                ..Default::default()
            },
            _ => TaskEdit {
                status: Some(Status::Todo),
                ..Default::default()
            },
        };
        // A task may be finished when an order is asked for; that rejection is expected.
        let _ = store.edit(id, edit, now());
        round = round.wrapping_add(1);
    }
}

#[test]
#[ignore = "kills a child process 100 times, run in release mode"]
fn killing_the_writer_never_damages_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_or_create(dir.path().join("store")).unwrap();
    for number in 1..=TASKS {
        let new = NewTask {
            title: format!("할 일 {number}"),
            ..Default::default()
        };
        store.add(new, now()).unwrap();
    }

    let mut killed_while_running = 0;
    for round in 0..ROUNDS {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["crash_test_writer", "--exact", "--ignored", "--nocapture"])
            .env(STORE_VARIABLE, store.root())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(30 + round * 7 % 60));
        if child.try_wait().unwrap().is_none() {
            killed_while_running += 1;
        }
        child.kill().unwrap();
        child.wait().unwrap();

        let report = store.load().unwrap();
        assert!(
            report.problems.is_empty(),
            "round {round}: {:?}",
            report.problems
        );
        assert_eq!(report.tasks.len(), TASKS as usize, "round {round}");
        for stored in &report.tasks {
            assert!(stored.task.detail.is_empty() || stored.task.detail.ends_with("한 줄\n"));
        }
    }
    assert_eq!(
        killed_while_running, ROUNDS,
        "the writer must be alive when it is killed"
    );
}
