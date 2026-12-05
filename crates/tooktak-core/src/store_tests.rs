use super::*;
use crate::ProblemKind;
use crate::model::parse_timestamp;
use std::fs;

fn now() -> Timestamp {
    parse_timestamp("2026-12-05T10:00:00+09:00").unwrap()
}

fn new_task(title: &str) -> NewTask {
    NewTask {
        title: title.into(),
        ..Default::default()
    }
}

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_or_create(dir.path().join("store")).unwrap();
    (dir, store)
}

#[test]
fn open_fails_when_the_folder_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nope");
    assert!(matches!(
        Store::open(&missing),
        Err(Error::StoreUnavailable { .. })
    ));
    assert!(!missing.exists());
}

#[test]
fn open_or_create_makes_the_folder() {
    let (_dir, store) = store();
    assert!(store.root().is_dir());
    assert!(Store::open(store.root()).is_ok());
    assert!(store.load().unwrap().tasks.is_empty());
}

#[test]
fn add_assigns_number_order_and_timestamps() {
    let (_dir, store) = store();
    let first = store.add(new_task("관리비 납부"), now()).unwrap();
    assert_eq!(first.task.id, 1);
    assert_eq!(first.task.order, Some(1));
    assert_eq!(first.task.status, Status::Todo);
    assert_eq!(first.task.due, None);
    assert_eq!(first.task.created, now());
    assert_eq!(first.task.updated, now());
    assert_eq!(first.file, "tasks/0001-관리비-납부.md");
    assert!(store.root().join(&first.file).is_file());

    let second = store.add(new_task("치과 예약"), now()).unwrap();
    assert_eq!((second.task.id, second.task.order), (2, Some(2)));

    let loaded = store.load().unwrap();
    assert!(loaded.problems.is_empty());
    assert_eq!(loaded.tasks, vec![first, second]);
}

#[test]
fn add_counts_numbers_in_the_trash() {
    let (_dir, store) = store();
    let trash = store.root().join("trash/tasks");
    fs::create_dir_all(&trash).unwrap();
    fs::write(
        trash.join("0005-old.md"),
        "---\nid: 5\ntitle: old\ncreated: 2026-12-01T10:00:00+09:00\nupdated: 2026-12-01T10:00:00+09:00\n---\n",
    )
    .unwrap();
    assert_eq!(store.add(new_task("새 할 일"), now()).unwrap().task.id, 6);
}

#[test]
fn add_with_a_taken_order_shifts_the_others() {
    let (_dir, store) = store();
    store.add(new_task("a"), now()).unwrap();
    store.add(new_task("b"), now()).unwrap();
    let front = store
        .add(
            NewTask {
                order: Some(1),
                ..new_task("c")
            },
            now(),
        )
        .unwrap();
    assert_eq!(front.task.order, Some(1));
    let orders: Vec<(u32, Option<u32>)> = store
        .load()
        .unwrap()
        .tasks
        .iter()
        .map(|s| (s.task.id, s.task.order))
        .collect();
    assert_eq!(orders, [(1, Some(2)), (2, Some(3)), (3, Some(1))]);
}

#[test]
fn add_finished_task_has_no_order_and_done_records_completion() {
    let (_dir, store) = store();
    let done = store
        .add(
            NewTask {
                status: Some(Status::Done),
                ..new_task("끝난 일")
            },
            now(),
        )
        .unwrap();
    assert_eq!(done.task.order, None);
    assert_eq!(done.task.completed, Some(now()));
    let err = store.add(
        NewTask {
            status: Some(Status::Cancelled),
            order: Some(1),
            ..new_task("x")
        },
        now(),
    );
    assert!(matches!(err, Err(Error::OrderOnFinished)));
    assert_eq!(store.load().unwrap().tasks.len(), 1);
}

#[test]
fn add_keeps_titles_with_awkward_characters() {
    let (_dir, store) = store();
    let added = store.add(new_task("세금/공과금: 12월 🎄"), now()).unwrap();
    assert_eq!(
        store.get(added.task.id).unwrap().0.task.title,
        "세금/공과금: 12월 🎄"
    );
}

#[test]
fn same_title_gets_separate_files() {
    let (_dir, store) = store();
    let a = store.add(new_task("같은 제목"), now()).unwrap();
    let b = store.add(new_task("같은 제목"), now()).unwrap();
    assert_ne!(a.file, b.file);
    assert_eq!(store.load().unwrap().tasks.len(), 2);
}

#[test]
fn load_reads_only_markdown_files_directly_under_tasks() {
    let (_dir, store) = store();
    store.add(new_task("정상"), now()).unwrap();
    let tasks = store.root().join("tasks");
    fs::write(tasks.join(".hidden.md"), "junk").unwrap();
    fs::write(tasks.join("notes.txt"), "junk").unwrap();
    fs::create_dir_all(tasks.join("sub")).unwrap();
    fs::write(tasks.join("sub/0009-x.md"), "junk").unwrap();
    let loaded = store.load().unwrap();
    assert_eq!(loaded.tasks.len(), 1);
    assert!(loaded.problems.is_empty());
}

#[test]
fn load_reports_unreadable_files_and_keeps_the_rest() {
    let (_dir, store) = store();
    store.add(new_task("정상"), now()).unwrap();
    let broken = store.root().join("tasks/broken.md");
    fs::write(&broken, "not a task").unwrap();
    let loaded = store.load().unwrap();
    assert_eq!(loaded.tasks.len(), 1);
    assert_eq!(loaded.problems.len(), 1);
    assert_eq!(loaded.problems[0].kind, ProblemKind::Unreadable);
    assert_eq!(loaded.problems[0].file, "tasks/broken.md");
    assert_eq!(fs::read_to_string(&broken).unwrap(), "not a task");
}

#[test]
fn get_finds_by_number_not_by_file_name() {
    let (_dir, store) = store();
    let added = store.add(new_task("이름 변경"), now()).unwrap();
    fs::rename(
        store.root().join(&added.file),
        store.root().join("tasks/renamed.md"),
    )
    .unwrap();
    let (found, _) = store.get(1).unwrap();
    assert_eq!(found.file, "tasks/renamed.md");
    assert!(matches!(store.get(7), Err(Error::TaskNotFound(7))));
}

#[test]
fn write_atomic_replaces_content_without_leftovers() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.md");
    write_atomic(&path, b"one").unwrap();
    write_atomic(&path, b"two").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"two");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn write_if_changed_skips_identical_content() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.md");
    assert!(write_if_changed(&path, b"one").unwrap());
    assert!(!write_if_changed(&path, b"one").unwrap());
    assert!(write_if_changed(&path, b"two").unwrap());
}
