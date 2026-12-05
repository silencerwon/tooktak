//! Files made or changed outside Tooktak (User Story 4).

use std::fs;
use std::path::PathBuf;

use tooktak_core::model::parse_timestamp;
use tooktak_core::{
    Error, Filter, NewTask, ProblemKind, Status, Store, TaskEdit, Timestamp, query,
};

const STAMPS: &str = "created: 2026-12-01T10:00:00+09:00\nupdated: 2026-12-01T10:00:00+09:00\n";

fn now() -> Timestamp {
    parse_timestamp("2026-12-05T10:00:00+09:00").unwrap()
}

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_or_create(dir.path().join("store")).unwrap();
    store
        .add(
            NewTask {
                title: "A".into(),
                ..Default::default()
            },
            now(),
        )
        .unwrap();
    store
        .add(
            NewTask {
                title: "B".into(),
                ..Default::default()
            },
            now(),
        )
        .unwrap();
    (dir, store)
}

fn put(store: &Store, name: &str, text: &str) -> PathBuf {
    let path = store.root().join("tasks").join(name);
    fs::write(&path, text).unwrap();
    path
}

fn kinds(store: &Store) -> Vec<(ProblemKind, String)> {
    store
        .load()
        .unwrap()
        .problems
        .into_iter()
        .map(|p| (p.kind, p.file))
        .collect()
}

#[test]
fn hand_edited_values_are_read_as_written() {
    let (_dir, store) = store();
    let file = store.root().join(store.get(1).unwrap().0.file);
    let text = fs::read_to_string(&file)
        .unwrap()
        .replace("title: A", "title: 직접 고친 제목\ndue: 2026-12-24");
    fs::write(&file, text).unwrap();
    let task = store.get(1).unwrap().0.task;
    assert_eq!(task.title, "직접 고친 제목");
    assert_eq!(task.due.unwrap().to_file_string(), "2026-12-24");
}

#[test]
fn hand_made_file_appears_in_the_list() {
    let (_dir, store) = store();
    put(
        &store,
        "my-own-name.md",
        &format!("---\ntooktak: 1\nid: 10\ntitle: 직접 만든 할 일\norder: 7\n{STAMPS}---\n본문\n"),
    );
    let report = store.load().unwrap();
    assert!(report.problems.is_empty());
    let made = report.tasks.iter().find(|s| s.task.id == 10).unwrap();
    assert_eq!(
        (made.task.title.as_str(), made.task.order),
        ("직접 만든 할 일", Some(7))
    );
    assert_eq!(made.file, "tasks/my-own-name.md");
}

#[test]
fn title_only_file_gets_missing_values_written_once() {
    let (_dir, store) = store();
    let path = put(
        &store,
        "note.md",
        "---\ntitle: 제목만\nmemo: 유지\n---\n본문 그대로\n",
    );
    let report = store.load().unwrap();
    let filled = report
        .tasks
        .iter()
        .find(|s| s.task.title == "제목만")
        .unwrap();
    assert_eq!(filled.task.id, 3);
    assert_eq!(filled.task.order, Some(3));
    assert_eq!(filled.task.status, Status::Todo);
    assert_eq!(filled.task.format_version, 1);
    assert_eq!(filled.task.created, filled.task.updated);

    let written = fs::read_to_string(&path).unwrap();
    assert!(
        written.starts_with(
            "---\ntooktak: 1\nid: 3\ntitle: 제목만\nstatus: todo\norder: 3\ncreated: "
        )
    );
    assert!(
        written.ends_with("memo: 유지\n---\n본문 그대로\n"),
        "{written}"
    );

    store.load().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), written);
    assert_eq!(store.get(3).unwrap().0.task.title, "제목만");
}

#[test]
fn several_files_without_numbers_get_distinct_numbers() {
    let (_dir, store) = store();
    put(&store, "x.md", "---\ntitle: X\n---\n");
    put(&store, "y.md", "---\ntitle: Y\nstatus: done\n---\n");
    let report = store.load().unwrap();
    let find = |title: &str| {
        report
            .tasks
            .iter()
            .find(|s| s.task.title == title)
            .unwrap()
            .task
            .clone()
    };
    assert_eq!((find("X").id, find("X").order), (3, Some(3)));
    assert_eq!((find("Y").id, find("Y").order), (4, None));
}

#[test]
fn a_rejected_command_does_not_write_missing_values() {
    let (_dir, store) = store();
    let path = put(&store, "note.md", "---\ntitle: 제목만\n---\n");
    assert!(matches!(store.get(99), Err(Error::TaskNotFound(99))));
    let edit = TaskEdit {
        title: Some("x".into()),
        ..Default::default()
    };
    assert!(matches!(
        store.edit(99, edit, now()),
        Err(Error::TaskNotFound(99))
    ));
    assert!(matches!(store.remove(99), Err(Error::TaskNotFound(99))));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\ntitle: 제목만\n---\n"
    );
}

#[test]
fn unreadable_files_are_reported_and_never_changed() {
    let (_dir, store) = store();
    let cases = [
        ("no-front-matter.md", "not a task"),
        ("unclosed.md", "---\ntitle: 닫히지 않음\n"),
        ("bad-yaml.md", "---\ntitle: [깨진 yaml\n---\n"),
        ("no-title.md", "---\nid: 50\n---\n"),
        ("bad-type.md", "---\ntitle: 형식\norder: 첫째\n---\n"),
    ];
    let paths: Vec<PathBuf> = cases
        .iter()
        .map(|(name, text)| put(&store, name, text))
        .collect();
    let report = store.load().unwrap();
    assert_eq!(report.tasks.len(), 2);
    assert_eq!(report.problems.len(), cases.len());
    for problem in &report.problems {
        assert_eq!(problem.kind, ProblemKind::Unreadable);
        assert!(!problem.message.is_empty());
    }
    for (path, (_, text)) in paths.iter().zip(cases) {
        assert_eq!(fs::read_to_string(path).unwrap(), text);
    }
    // The unreadable file's number is not taken into account for new numbers.
    assert_eq!(
        store
            .add(
                NewTask {
                    title: "C".into(),
                    ..Default::default()
                },
                now()
            )
            .unwrap()
            .task
            .id,
        3
    );
}

#[test]
fn duplicate_numbers_are_listed_reported_and_protected() {
    let (_dir, store) = store();
    let original = store.root().join(store.get(1).unwrap().0.file);
    let copy = put(&store, "copy.md", &fs::read_to_string(&original).unwrap());
    let report = store.load().unwrap();
    assert_eq!(report.tasks.iter().filter(|s| s.task.id == 1).count(), 2);
    let duplicates: Vec<_> = report
        .problems
        .iter()
        .filter(|p| p.kind == ProblemKind::DuplicateId)
        .collect();
    assert_eq!(duplicates.len(), 2);

    let edit = TaskEdit {
        title: Some("x".into()),
        ..Default::default()
    };
    assert!(matches!(
        store.edit(1, edit, now()),
        Err(Error::DuplicateId(1))
    ));
    assert!(matches!(store.remove(1), Err(Error::DuplicateId(1))));
    assert!(original.is_file() && copy.is_file());
    assert!(
        store
            .edit(
                2,
                TaskEdit {
                    title: Some("ok".into()),
                    ..Default::default()
                },
                now()
            )
            .is_ok()
    );
}

#[test]
fn tasks_sharing_an_order_are_sorted_by_number() {
    let (_dir, store) = store();
    put(
        &store,
        "tie.md",
        &format!("---\nid: 9\ntitle: 같은 순서\norder: 1\n{STAMPS}---\n"),
    );
    let report = store.load().unwrap();
    let listed: Vec<u32> = query::select(&report.tasks, &Filter::default(), now())
        .iter()
        .map(|s| s.task.id)
        .collect();
    assert_eq!(listed, [1, 9, 2]);
}

#[test]
fn newer_format_files_are_read_reported_and_preserved() {
    let (_dir, store) = store();
    let path = put(
        &store,
        "future.md",
        &format!("---\ntooktak: 2\nid: 20\ntitle: 미래 포맷\npriority: high\n{STAMPS}---\n"),
    );
    assert_eq!(
        kinds(&store),
        [(ProblemKind::NewerFormat, "tasks/future.md".to_string())]
    );
    store
        .edit(
            20,
            TaskEdit {
                title: Some("고친 제목".into()),
                ..Default::default()
            },
            now(),
        )
        .unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("---\ntooktak: 2\nid: 20\ntitle: 고친 제목\n"));
    assert!(text.contains("\npriority: high\n"));
}

#[test]
fn missing_attachments_are_reported_but_the_task_loads() {
    let (_dir, store) = store();
    put(
        &store,
        "lost.md",
        &format!(
            "---\nid: 30\ntitle: 첨부 없음\nattachments:\n- attachments/0030/gone.png\n{STAMPS}---\n"
        ),
    );
    assert_eq!(
        kinds(&store),
        [(ProblemKind::MissingAttachment, "tasks/lost.md".to_string())]
    );
    assert_eq!(
        store.get(30).unwrap().0.task.attachments,
        ["attachments/0030/gone.png"]
    );
}

#[test]
fn finished_task_with_leftover_order_is_left_alone() {
    let (_dir, store) = store();
    let text =
        format!("---\ntooktak: 1\nid: 40\ntitle: 직접 완료\nstatus: done\norder: 5\n{STAMPS}---\n");
    let path = put(&store, "done.md", &text);
    let report = store.load().unwrap();
    assert!(report.problems.is_empty());
    let listed: Vec<u32> = query::select(&report.tasks, &Filter::default(), now())
        .iter()
        .map(|s| s.task.id)
        .collect();
    assert_eq!(listed, [1, 2]);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    // Its leftover order does not push new tasks back.
    assert_eq!(
        store
            .add(
                NewTask {
                    title: "C".into(),
                    ..Default::default()
                },
                now()
            )
            .unwrap()
            .task
            .order,
        Some(3)
    );
}
