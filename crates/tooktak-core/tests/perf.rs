//! SC-002: the default list of a store with 1,000 tasks is ready within one second.
//! Run with `cargo test --release -- --ignored`.

use std::fs;
use std::time::{Duration, Instant};

use tooktak_core::model::parse_timestamp;
use tooktak_core::{Filter, Store, query};

#[test]
#[ignore = "performance test, run in release mode"]
fn default_list_of_1000_tasks_takes_less_than_a_second() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_or_create(dir.path().join("store")).unwrap();
    for id in 1..=1000u32 {
        let status = if id % 4 == 0 { "done" } else { "todo" };
        let order = if id % 4 == 0 {
            String::new()
        } else {
            format!("order: {id}\n")
        };
        let text = format!(
            "---\ntooktak: 1\nid: {id}\ntitle: 할 일 {id}\nstatus: {status}\n{order}due: 2026-12-10\n\
             created: 2026-12-01T10:00:00+09:00\nupdated: 2026-12-01T10:00:00+09:00\n\
             links:\n- https://example.com/{id}\n---\n상세 내용 {id}\n"
        );
        fs::write(
            store.root().join(format!("tasks/{id:04}-할-일-{id}.md")),
            text,
        )
        .unwrap();
    }
    let now = parse_timestamp("2026-12-05T10:00:00+09:00").unwrap();

    // The files above are from before feature 004: the first load writes an identifier into
    // each of them, once. That one-time cost is not what SC-002 is about.
    let started = Instant::now();
    store.load().unwrap();
    println!(
        "first load, writing 1000 identifiers: {:?}",
        started.elapsed()
    );

    let started = Instant::now();
    let report = store.load().unwrap();
    let listed = query::select(&report.tasks, &Filter::default(), now);
    let elapsed = started.elapsed();

    assert!(report.problems.is_empty());
    assert_eq!(listed.len(), 750);
    assert!(elapsed < Duration::from_secs(1), "took {elapsed:?}");
    println!("1,000 tasks listed in {elapsed:?}");
}

/// Feature 004, SC-007: reconciliation does not slow the list down, and a store where
/// 100 numbers are shared is settled within a second.
#[test]
#[ignore = "performance test, run in release mode"]
fn reconciling_100_shared_numbers_takes_less_than_a_second() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_or_create(dir.path().join("store")).unwrap();
    let file = |id: u32, device: &str, minute: u32| {
        let uid = format!(
            "{:08x}-0000-4000-8000-{id:012}",
            u32::from(device.as_bytes()[0])
        );
        let text = format!(
            "---\ntooktak: 1\nid: {id}\nuid: {uid}\ntitle: {device} {id}\nstatus: todo\norder: {id}\n\
             created: 2026-12-01T10:{minute:02}:00+09:00\nupdated: 2026-12-01T10:{minute:02}:00+09:00\n---\n상세\n"
        );
        fs::write(
            store.root().join(format!("tasks/{id:04}-{device}.md")),
            text,
        )
        .unwrap();
    };
    for id in 1..=1000u32 {
        file(id, "mac", 0);
        if id > 900 {
            file(id, "phone", 1);
        }
    }

    let started = Instant::now();
    let report = store.load().unwrap();
    let elapsed = started.elapsed();
    assert_eq!(report.tasks.len(), 1100);
    assert!(report.problems.is_empty());
    assert_eq!(store.take_reconciled().len(), 100);
    assert!(elapsed < Duration::from_secs(1), "took {elapsed:?}");

    let started = Instant::now();
    store.load().unwrap();
    let again = started.elapsed();
    assert!(store.take_reconciled().is_empty());
    assert!(again < Duration::from_secs(1), "took {again:?}");
    println!("reconcile: {elapsed:?}, load without overlaps: {again:?}");
}
