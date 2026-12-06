use super::*;
use crate::attach;
use crate::model::parse_timestamp;
use std::fs;

fn now() -> Timestamp {
    parse_timestamp("2026-12-05T10:00:00+09:00").unwrap()
}

fn later() -> Timestamp {
    parse_timestamp("2026-12-05T11:00:00+09:00").unwrap()
}

fn new_task(title: &str) -> NewTask {
    NewTask {
        title: title.into(),
        ..Default::default()
    }
}

fn store_with(titles: &[&str]) -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_or_create(dir.path().join("store")).unwrap();
    for title in titles {
        store.add(new_task(title), now()).unwrap();
    }
    (dir, store)
}

fn orders(store: &Store) -> Vec<(u32, Option<u32>)> {
    store
        .load()
        .unwrap()
        .tasks
        .iter()
        .map(|s| (s.task.id, s.task.order))
        .collect()
}

fn outside_file(dir: &tempfile::TempDir, name: &str, content: &[u8]) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, content).unwrap();
    path
}

// ---- User Story 2 ----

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
fn edit_changes_only_the_given_fields() {
    let (_dir, store) = store_with(&["관리비 납부"]);
    let before = store.get(1).unwrap().0;
    let due = Due::parse_file("2026-12-10").unwrap();
    let edit = TaskEdit {
        title: Some("관리비 이체".into()),
        due: Some(Some(due)),
        ..Default::default()
    };
    let after = store.edit(1, edit, later()).unwrap();
    assert_eq!(after.task.title, "관리비 이체");
    assert_eq!(after.task.due, Some(due));
    assert_eq!(after.task.updated, later());
    assert_eq!(after.task.created, before.task.created);
    assert_eq!(
        (after.task.id, after.task.order, after.task.status),
        (1, Some(1), Status::Todo)
    );
    assert_eq!(after.file, before.file);
    assert_eq!(store.get(1).unwrap().0, after);
}

#[test]
fn edit_moves_a_task_to_the_front() {
    let (_dir, store) = store_with(&["A", "B", "C"]);
    store
        .edit(
            3,
            TaskEdit {
                order: Some(1),
                ..Default::default()
            },
            later(),
        )
        .unwrap();
    assert_eq!(orders(&store), [(1, Some(2)), (2, Some(3)), (3, Some(1))]);
}

#[test]
fn completing_records_the_time_and_clears_the_order() {
    let (_dir, store) = store_with(&["A", "B"]);
    let done = store
        .edit(
            1,
            TaskEdit {
                status: Some(Status::Done),
                ..Default::default()
            },
            later(),
        )
        .unwrap();
    assert_eq!(done.task.completed, Some(later()));
    assert_eq!(done.task.order, None);
    assert_eq!(orders(&store), [(1, None), (2, Some(2))]);

    let reopened = store
        .edit(
            1,
            TaskEdit {
                status: Some(Status::Todo),
                ..Default::default()
            },
            later(),
        )
        .unwrap();
    assert_eq!(reopened.task.completed, None);
    assert_eq!(reopened.task.order, Some(3));
}

#[test]
fn cancelling_clears_the_order_without_a_completion_time() {
    let (_dir, store) = store_with(&["A"]);
    let cancelled = store
        .edit(
            1,
            TaskEdit {
                status: Some(Status::Cancelled),
                ..Default::default()
            },
            later(),
        )
        .unwrap();
    assert_eq!(
        (cancelled.task.order, cancelled.task.completed),
        (None, None)
    );
    let done = store
        .edit(
            1,
            TaskEdit {
                status: Some(Status::Done),
                ..Default::default()
            },
            later(),
        )
        .unwrap();
    assert_eq!(done.task.completed, Some(later()));
}

#[test]
fn rejected_edits_change_nothing() {
    let (_dir, store) = store_with(&["A", "B"]);
    store
        .edit(
            2,
            TaskEdit {
                status: Some(Status::Done),
                ..Default::default()
            },
            now(),
        )
        .unwrap();
    let path = store.root().join(store.get(2).unwrap().0.file);
    let before = fs::read(&path).unwrap();

    let on_finished = store.edit(
        2,
        TaskEdit {
            order: Some(1),
            ..Default::default()
        },
        later(),
    );
    assert!(matches!(on_finished, Err(Error::OrderOnFinished)));
    let zero = store.edit(
        1,
        TaskEdit {
            order: Some(0),
            ..Default::default()
        },
        later(),
    );
    assert!(matches!(zero, Err(Error::InvalidOrder)));
    let empty = store.edit(
        1,
        TaskEdit {
            title: Some("  ".into()),
            ..Default::default()
        },
        later(),
    );
    assert!(matches!(empty, Err(Error::EmptyTitle)));
    let finishing = TaskEdit {
        status: Some(Status::Done),
        order: Some(1),
        ..Default::default()
    };
    assert!(matches!(
        store.edit(1, finishing, later()),
        Err(Error::OrderOnFinished)
    ));
    let missing = store.edit(
        9,
        TaskEdit {
            title: Some("x".into()),
            ..Default::default()
        },
        later(),
    );
    assert!(matches!(missing, Err(Error::TaskNotFound(9))));

    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(orders(&store), [(1, Some(1)), (2, None)]);
}

#[test]
fn edit_with_the_same_values_does_not_touch_the_file() {
    let (_dir, store) = store_with(&["A"]);
    let same = TaskEdit {
        title: Some("A".into()),
        order: Some(1),
        status: Some(Status::Todo),
        ..Default::default()
    };
    let after = store.edit(1, same, later()).unwrap();
    assert_eq!(after.task.updated, now());
}

#[test]
fn edit_clears_the_due_date() {
    let (_dir, store) = store_with(&[]);
    let due = Due::parse_file("2026-12-10").unwrap();
    store
        .add(
            NewTask {
                due: Some(due),
                ..new_task("A")
            },
            now(),
        )
        .unwrap();
    let after = store
        .edit(
            1,
            TaskEdit {
                due: Some(None),
                ..Default::default()
            },
            later(),
        )
        .unwrap();
    assert_eq!(after.task.due, None);
    assert!(
        !fs::read_to_string(store.root().join(after.file))
            .unwrap()
            .contains("due:")
    );
}

// ---- User Story 3 ----

#[test]
fn add_keeps_links_source_text_and_a_copy_of_attachments() {
    let (dir, store) = store_with(&[]);
    let capture = outside_file(&dir, "capture.png", b"\x89PNG fake");
    let source = "[Web발신]  반품 접수 완료 \n\n  줄 끝 공백  \n마지막 줄바꿈 없음";
    let new = NewTask {
        links: vec![
            "https://example.com/a".into(),
            "https://example.com/a".into(),
        ],
        attach: vec![capture.clone()],
        source_text: Some(source.into()),
        ..new_task("택배 반품")
    };
    let added = store.add(new, now()).unwrap();
    assert_eq!(added.task.links, ["https://example.com/a"]);
    assert_eq!(added.task.attachments, [at(&store, 1, "capture.png")]);
    assert_eq!(
        added.task.source_text.as_deref(),
        Some(at(&store, 1, "source.txt").as_str())
    );

    fs::remove_file(&capture).unwrap();
    assert_eq!(
        fs::read(store.root().join(at(&store, 1, "capture.png"))).unwrap(),
        b"\x89PNG fake"
    );
    assert_eq!(
        fs::read(store.root().join(at(&store, 1, "source.txt"))).unwrap(),
        source.as_bytes()
    );
    assert_eq!(store.get(1).unwrap().0, added);
}

#[test]
fn attachments_with_the_same_name_are_both_kept() {
    let (dir, store) = store_with(&[]);
    let first = outside_file(&dir, "a.png", b"one");
    fs::create_dir(dir.path().join("other")).unwrap();
    let second = outside_file(&dir, "other/a.png", b"two");
    let reserved = outside_file(&dir, "source.txt", b"not the source text");
    let new = NewTask {
        attach: vec![first, second, reserved],
        source_text: Some("원문".into()),
        ..new_task("A")
    };
    let added = store.add(new, now()).unwrap();
    assert_eq!(
        added.task.attachments,
        [
            at(&store, 1, "a.png"),
            at(&store, 1, "a-2.png"),
            at(&store, 1, "source-2.txt")
        ]
    );
    assert_eq!(
        fs::read(store.root().join(at(&store, 1, "a-2.png"))).unwrap(),
        b"two"
    );
    assert_eq!(
        fs::read(store.root().join(at(&store, 1, "source.txt"))).unwrap(),
        "원문".as_bytes()
    );
}

#[test]
fn missing_attachment_source_rejects_the_whole_command() {
    let (dir, store) = store_with(&["A"]);
    let good = outside_file(&dir, "good.png", b"x");
    let new = NewTask {
        attach: vec![good.clone(), dir.path().join("nope.png")],
        ..new_task("B")
    };
    assert!(matches!(
        store.add(new, now()),
        Err(Error::AttachmentNotFound(_))
    ));
    assert_eq!(store.load().unwrap().tasks.len(), 1);
    assert!(!store.root().join("attachments").exists());

    let edit = TaskEdit {
        attach: vec![good, dir.path().join("nope.png")],
        ..Default::default()
    };
    assert!(matches!(
        store.edit(1, edit, later()),
        Err(Error::AttachmentNotFound(_))
    ));
    assert!(!store.root().join("attachments").exists());
    assert_eq!(store.get(1).unwrap().0.task.updated, now());
}

#[test]
fn edit_adds_and_removes_sources() {
    let (dir, store) = store_with(&["A"]);
    let capture = outside_file(&dir, "capture.png", b"img");
    let edit = TaskEdit {
        add_links: vec![
            "https://example.com/a".into(),
            "http://example.com/b".into(),
        ],
        attach: vec![capture],
        source_text: Some(Some("원문 텍스트".into())),
        ..Default::default()
    };
    let with = store.edit(1, edit, later()).unwrap();
    assert_eq!(with.task.links.len(), 2);
    assert_eq!(with.task.attachments, [at(&store, 1, "capture.png")]);
    assert!(attach::exists(store.root(), &at(&store, 1, "source.txt")));

    let edit = TaskEdit {
        remove_links: vec!["https://example.com/a".into()],
        detach: vec!["capture.png".into()],
        source_text: Some(None),
        ..Default::default()
    };
    let without = store.edit(1, edit, later()).unwrap();
    assert_eq!(without.task.links, ["http://example.com/b"]);
    assert!(without.task.attachments.is_empty());
    assert_eq!(without.task.source_text, None);
    assert!(!store.root().join(at(&store, 1, "capture.png")).exists());
    assert!(!store.root().join(at(&store, 1, "source.txt")).exists());
}

#[test]
fn invalid_links_and_unknown_attachment_names_are_rejected() {
    let (_dir, store) = store_with(&["A"]);
    let bad_link = TaskEdit {
        add_links: vec!["ftp://example.com".into()],
        ..Default::default()
    };
    assert!(matches!(
        store.edit(1, bad_link, later()),
        Err(Error::InvalidLink(_))
    ));
    let bad_detach = TaskEdit {
        detach: vec!["nope.png".into()],
        ..Default::default()
    };
    assert!(matches!(
        store.edit(1, bad_detach, later()),
        Err(Error::AttachmentNotFound(_))
    ));
    let new = NewTask {
        links: vec!["example.com".into()],
        ..new_task("B")
    };
    assert!(matches!(store.add(new, now()), Err(Error::InvalidLink(_))));
}

#[test]
fn attachment_lookup_ignores_unicode_normalization() {
    let (dir, store) = store_with(&[]);
    let nfd_name = "\u{1112}\u{1161}\u{11ab}.png"; // 한.png in decomposed form
    let file = outside_file(&dir, nfd_name, b"img");
    let added = store
        .add(
            NewTask {
                attach: vec![file],
                ..new_task("A")
            },
            now(),
        )
        .unwrap();
    assert_eq!(added.task.attachments, [at(&store, 1, "한.png")]);
    assert!(attach::exists(store.root(), &at(&store, 1, "한.png")));
    assert!(attach::exists(store.root(), &at(&store, 1, nfd_name)));
    assert!(!attach::exists(store.root(), &at(&store, 1, "없음.png")));
}
