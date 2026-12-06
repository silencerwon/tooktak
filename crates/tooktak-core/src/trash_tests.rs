use crate::model::parse_timestamp;
use crate::{Error, NewTask, Status, Store, TaskEdit, Timestamp};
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

/// A store with task 1 (plain) and task 2 (with an attachment and a source text).
fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_or_create(dir.path().join("store")).unwrap();
    store.add(new_task("A"), now()).unwrap();
    let image = dir.path().join("receipt.jpg");
    fs::write(&image, b"img").unwrap();
    let with_sources = NewTask {
        attach: vec![image],
        source_text: Some("원문".into()),
        ..new_task("B")
    };
    store.add(with_sources, now()).unwrap();
    (dir, store)
}

fn ids(store: &Store) -> Vec<u32> {
    store
        .load()
        .unwrap()
        .tasks
        .iter()
        .map(|s| s.task.id)
        .collect()
}

/// The path of a task's attachment file. The folder name ends with part of the task's
/// identifier, so tests look the folder up by its number.
fn at(store: &Store, id: u32, rest: &str) -> String {
    let prefix = format!("{id:04}");
    let folder = ["attachments", "trash/attachments"]
        .iter()
        .filter_map(|dir| fs::read_dir(store.root().join(dir)).ok())
        .flat_map(|entries| entries.flatten())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .find(|name| name.starts_with(&prefix))
        .unwrap_or_else(|| format!("{prefix}-missing"));
    if rest.is_empty() {
        format!("attachments/{folder}")
    } else {
        format!("attachments/{folder}/{rest}")
    }
}

#[test]
fn remove_moves_the_task_and_its_attachments_to_the_trash() {
    let (_dir, store) = store();
    let before = store.get(2).unwrap().0;
    let removed = store.remove(2, now()).unwrap();
    let mut expected = before.task.clone();
    expected.trashed = Some(now());
    assert_eq!(removed.task, expected);
    assert_eq!(ids(&store), [1]);
    assert!(!store.root().join(at(&store, 2, "")).exists());
    assert!(
        store
            .root()
            .join(format!("trash/{}", at(&store, 2, "receipt.jpg")))
            .is_file()
    );
    assert!(
        store
            .root()
            .join(format!("trash/{}", at(&store, 2, "source.txt")))
            .is_file()
    );
    let trashed = store.trashed().unwrap().tasks;
    assert_eq!(trashed.len(), 1);
    assert_eq!(trashed[0].task, expected);
    assert!(trashed[0].file.starts_with("trash/tasks/0002-"));
    assert!(matches!(store.get(2), Err(Error::TaskNotFound(2))));
    assert!(matches!(
        store.remove(2, now()),
        Err(Error::TaskNotFound(2))
    ));
}

#[test]
fn restore_brings_everything_back_unchanged() {
    let (_dir, store) = store();
    let before = store.get(2).unwrap().0;
    store.remove(2, now()).unwrap();
    let restored = store.restore(2).unwrap();
    assert_eq!(restored, before);
    assert_eq!(store.get(2).unwrap().0, before);
    assert!(store.root().join(at(&store, 2, "receipt.jpg")).is_file());
    assert!(store.trashed().unwrap().tasks.is_empty());
    assert!(matches!(store.restore(2), Err(Error::TaskNotFound(2))));
}

#[test]
fn restore_keeps_the_order_even_when_it_is_taken() {
    let (_dir, store) = store();
    store.remove(2, now()).unwrap();
    let third = store.add(new_task("C"), now()).unwrap();
    assert_eq!((third.task.id, third.task.order), (3, Some(2)));
    assert_eq!(store.restore(2).unwrap().task.order, Some(2));
}

#[test]
fn numbers_in_the_trash_are_not_reused() {
    let (_dir, store) = store();
    store.remove(2, now()).unwrap();
    assert_eq!(store.add(new_task("C"), now()).unwrap().task.id, 3);
}

#[test]
fn purge_deletes_the_task_file_and_attachments() {
    let (_dir, store) = store();
    store.remove(2, now()).unwrap();
    assert!(matches!(store.purge(1), Err(Error::TaskNotFound(1))));
    let purged = store.purge(2).unwrap();
    assert_eq!(purged.task.title, "B");
    assert!(store.trashed().unwrap().tasks.is_empty());
    assert!(
        !store
            .root()
            .join(format!("trash/{}", at(&store, 2, "")))
            .exists()
    );
    assert!(matches!(store.restore(2), Err(Error::TaskNotFound(2))));
    assert_eq!(ids(&store), [1]);
}

#[test]
fn interrupted_remove_finishes_when_run_again() {
    let (_dir, store) = store();
    // Simulate a stop after the attachment folder moved but before the task file moved.
    fs::create_dir_all(store.root().join("trash/attachments")).unwrap();
    fs::rename(
        store.root().join(at(&store, 2, "")),
        store.root().join(format!("trash/{}", at(&store, 2, ""))),
    )
    .unwrap();
    store.remove(2, now()).unwrap();
    assert_eq!(ids(&store), [1]);
    assert!(
        store
            .root()
            .join(format!("trash/{}", at(&store, 2, "receipt.jpg")))
            .is_file()
    );
}

#[test]
fn interrupted_restore_finishes_when_run_again() {
    let (_dir, store) = store();
    let before = store.get(2).unwrap().0;
    store.remove(2, now()).unwrap();
    // Simulate a stop after the task file moved back but before the attachment folder moved.
    let trashed = store.trashed().unwrap().tasks.remove(0);
    fs::rename(
        store.root().join(&trashed.file),
        store.root().join(&before.file),
    )
    .unwrap();
    assert_eq!(store.restore(2).unwrap(), before);
    assert!(store.root().join(at(&store, 2, "receipt.jpg")).is_file());
    assert!(
        !store
            .root()
            .join(format!("trash/{}", at(&store, 2, "")))
            .exists()
    );
}

#[test]
fn finished_tasks_can_be_removed_and_restored() {
    let (_dir, store) = store();
    store
        .edit(
            1,
            TaskEdit {
                status: Some(Status::Done),
                ..Default::default()
            },
            now(),
        )
        .unwrap();
    let before = store.get(1).unwrap().0;
    store.remove(1, now()).unwrap();
    assert_eq!(store.restore(1).unwrap(), before);
}

#[test]
fn the_trash_time_is_written_on_remove_and_dropped_on_restore() {
    let (_dir, store) = store();
    let later = parse_timestamp("2026-12-06T09:00:00+09:00").unwrap();
    let before = fs::read_to_string(store.root().join(store.get(2).unwrap().0.file)).unwrap();
    let removed = store.remove(2, later).unwrap();
    let in_trash = fs::read_to_string(store.root().join(&removed.file)).unwrap();
    assert!(in_trash.contains("\ntrashed: 2026-12-06T09:00:00+09:00\n"));
    assert_eq!(
        in_trash.replace("trashed: 2026-12-06T09:00:00+09:00\n", ""),
        before
    );
    let restored = store.restore(2).unwrap();
    assert_eq!(
        fs::read_to_string(store.root().join(&restored.file)).unwrap(),
        before
    );
}

#[test]
fn only_the_files_of_the_task_move() {
    let (_dir, store) = store();
    let folder = store.root().join(at(&store, 2, ""));
    fs::write(folder.join("stray.txt"), "남의 파일").unwrap();
    store.remove(2, now()).unwrap();
    assert!(folder.join("stray.txt").is_file());
    assert!(!folder.join("receipt.jpg").exists());
}
