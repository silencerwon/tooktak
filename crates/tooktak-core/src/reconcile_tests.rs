use super::*;
use crate::model::parse_timestamp;
use crate::store::{NewTask, TaskEdit};
use std::path::PathBuf;

const UID_A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const UID_B: &str = "bbbbbbbb-0000-4000-8000-000000000002";
const UID_C: &str = "cccccccc-0000-4000-8000-000000000003";

fn at(raw: &str) -> Timestamp {
    parse_timestamp(raw).unwrap()
}

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_or_create(dir.path().join("store")).unwrap();
    (dir, store)
}

/// A complete task file. `extra` is inserted before the closing line.
fn text(id: u32, uid: &str, title: &str, created: &str, updated: &str, extra: &str) -> String {
    format!(
        "---\ntooktak: 1\nid: {id}\nuid: {uid}\ntitle: {title}\nstatus: todo\norder: {id}\n\
         created: {created}\nupdated: {updated}\n{extra}---\n본문 {title}\n"
    )
}

fn put(store: &Store, relative: &str, content: &str) -> PathBuf {
    let path = store.root().join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, content).unwrap();
    path
}

fn names(store: &Store, dir: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(store.root().join(dir))
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// Every file under the store with its content, for comparing two stores byte for byte.
fn snapshot(root: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                out.push((relative, fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

const EARLY: &str = "2026-12-05T10:00:00+09:00";
const LATE: &str = "2026-12-05T11:00:00+09:00";

// ---- Step 1: identifiers ----

#[test]
fn a_file_without_an_identifier_gets_one_and_nothing_else_changes() {
    let (_dir, store) = store();
    let before = format!(
        "---\ntooktak: 1\nid: 4\ntitle: 예전 파일\nstatus: todo\norder: 1\n\
         created: {EARLY}\nupdated: {LATE}\n---\n본문\n"
    );
    let path = put(&store, "tasks/0004-예전-파일.md", &before);
    let task = store.load().unwrap().tasks.remove(0).task;
    assert_eq!(task.updated, at(LATE));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        before.replace("id: 4\n", &format!("id: 4\nuid: {}\n", task.uid))
    );
    assert!(store.take_reconciled().is_empty());
}

#[test]
fn two_devices_fill_the_same_identifier() {
    let (_a, first) = store();
    let (_b, second) = store();
    let legacy = format!(
        "---\ntooktak: 1\nid: 4\ntitle: 예전 파일\nstatus: todo\norder: 1\n\
         created: {EARLY}\nupdated: {LATE}\n---\n본문\n"
    );
    put(&first, "tasks/0004-a.md", &legacy);
    put(&second, "tasks/0004-a.md", &legacy);
    first.load().unwrap();
    second.load().unwrap();
    assert_eq!(snapshot(first.root()), snapshot(second.root()));
}

#[test]
fn a_store_without_overlaps_is_not_written() {
    let (_dir, store) = store();
    store
        .add(
            NewTask {
                title: "A".into(),
                ..Default::default()
            },
            at(EARLY),
        )
        .unwrap();
    store
        .add(
            NewTask {
                title: "B".into(),
                ..Default::default()
            },
            at(EARLY),
        )
        .unwrap();
    store.remove(2, at(LATE)).unwrap();
    let modified = |store: &Store| -> Vec<_> {
        ["tasks", "trash/tasks"]
            .iter()
            .flat_map(|dir| fs::read_dir(store.root().join(dir)).unwrap().flatten())
            .map(|entry| (entry.path(), entry.metadata().unwrap().modified().unwrap()))
            .collect()
    };
    let before = (snapshot(store.root()), modified(&store));
    std::thread::sleep(std::time::Duration::from_millis(20));
    store.load().unwrap();
    store.trashed().unwrap();
    assert_eq!((snapshot(store.root()), modified(&store)), before);
    assert!(store.take_reconciled().is_empty());
    assert!(!store.root().join("conflicts").exists());
}

#[test]
fn unreadable_files_are_left_alone() {
    let (_dir, store) = store();
    let broken = put(&store, "tasks/broken.md", "---\nid: 1\ntitle: [\n");
    put(
        &store,
        "tasks/0001-a.md",
        &text(1, UID_A, "A", EARLY, EARLY, ""),
    );
    store.load().unwrap();
    assert_eq!(
        fs::read_to_string(broken).unwrap(),
        "---\nid: 1\ntitle: [\n"
    );
}

// ---- Step 4: numbers ----

#[test]
fn the_task_registered_first_keeps_the_number() {
    let (_dir, store) = store();
    let kept = text(2, UID_B, "먼저", EARLY, LATE, "");
    let moved = text(
        2,
        UID_A,
        "나중",
        LATE,
        LATE,
        "links:\n- https://example.com/a\n",
    );
    put(
        &store,
        "tasks/0001-기준.md",
        &text(1, UID_C, "기준", EARLY, EARLY, ""),
    );
    let kept_path = put(&store, "tasks/0002-먼저.md", &kept);
    put(&store, "tasks/0002-나중.md", &moved);

    let report = store.load().unwrap();
    let ids: Vec<(u32, &str)> = report
        .tasks
        .iter()
        .map(|s| (s.task.id, s.task.title.as_str()))
        .collect();
    assert_eq!(ids, [(1, "기준"), (2, "먼저"), (3, "나중")]);
    assert!(report.problems.is_empty());
    assert_eq!(fs::read_to_string(kept_path).unwrap(), kept);
    // Only the number and the record of the old number change.
    assert_eq!(
        fs::read_to_string(store.root().join("tasks/0003-나중.md")).unwrap(),
        moved
            .replace("id: 2\n", "id: 3\n")
            .replace("---\n본문", "prev_ids:\n- 2\n---\n본문")
    );
    assert!(!store.root().join("tasks/0002-나중.md").exists());
    assert_eq!(
        store.take_reconciled(),
        [Reconciled::Renumbered {
            uid: UID_A.into(),
            title: "나중".into(),
            prev_id: 2,
            id: 3
        }]
    );
    // Running again changes nothing.
    let after = snapshot(store.root());
    store.load().unwrap();
    assert_eq!(snapshot(store.root()), after);
    assert!(store.take_reconciled().is_empty());
}

#[test]
fn the_same_creation_time_is_settled_by_the_identifier() {
    let (_dir, store) = store();
    put(
        &store,
        "tasks/0001-x.md",
        &text(1, UID_B, "B", EARLY, EARLY, ""),
    );
    put(
        &store,
        "tasks/0001-y.md",
        &text(1, UID_A, "A", EARLY, EARLY, ""),
    );
    let report = store.load().unwrap();
    let ids: Vec<(u32, &str)> = report
        .tasks
        .iter()
        .map(|s| (s.task.id, s.task.title.as_str()))
        .collect();
    assert_eq!(ids, [(1, "A"), (2, "B")]);
}

#[test]
fn several_overlaps_get_new_numbers_in_creation_order() {
    let (_dir, store) = store();
    let mid = "2026-12-05T10:30:00+09:00";
    put(
        &store,
        "tasks/0001-a.md",
        &text(1, UID_A, "a1", EARLY, EARLY, ""),
    );
    put(
        &store,
        "tasks/0001-b.md",
        &text(1, UID_B, "b1", LATE, LATE, ""),
    );
    put(
        &store,
        "tasks/0001-c.md",
        &text(1, UID_C, "c1", mid, mid, ""),
    );
    put(
        &store,
        "tasks/0005-d.md",
        &text(
            5,
            "dddddddd-0000-4000-8000-000000000004",
            "d5",
            EARLY,
            EARLY,
            "",
        ),
    );
    put(
        &store,
        "tasks/0005-e.md",
        &text(
            5,
            "eeeeeeee-0000-4000-8000-000000000005",
            "e5",
            mid,
            mid,
            "",
        ),
    );
    let report = store.load().unwrap();
    let mut ids: Vec<(u32, &str)> = report
        .tasks
        .iter()
        .map(|s| (s.task.id, s.task.title.as_str()))
        .collect();
    ids.sort();
    // New numbers start after the largest one and follow the creation time: c1 and e5 were
    // created at the same time, so their identifiers decide.
    assert_eq!(ids, [(1, "a1"), (5, "d5"), (6, "c1"), (7, "e5"), (8, "b1")]);
}

#[test]
fn a_number_shared_with_a_trashed_task_is_settled_too() {
    let (_dir, store) = store();
    let trashed = text(
        1,
        UID_A,
        "휴지통",
        EARLY,
        EARLY,
        &format!("trashed: {LATE}\n"),
    );
    put(&store, "trash/tasks/0001-휴지통.md", &trashed);
    put(
        &store,
        "tasks/0001-목록.md",
        &text(1, UID_B, "목록", LATE, LATE, ""),
    );
    let report = store.load().unwrap();
    assert_eq!(report.tasks[0].task.id, 2);
    assert_eq!(report.tasks[0].task.prev_ids, [1]);
    assert_eq!(store.trashed().unwrap().tasks[0].task.id, 1);
}

#[test]
fn renumbering_keeps_attachments_where_they_are() {
    let (dir, store) = store();
    let image = dir.path().join("a.png");
    fs::write(&image, b"png").unwrap();
    let first = store
        .add(
            NewTask {
                title: "첨부".into(),
                attach: vec![image],
                source_text: Some("원문".into()),
                ..Default::default()
            },
            at(LATE),
        )
        .unwrap();
    put(
        &store,
        "tasks/0001-먼저.md",
        &text(1, UID_A, "먼저", EARLY, EARLY, ""),
    );
    let report = store.load().unwrap();
    let moved = report
        .tasks
        .iter()
        .find(|s| s.task.title == "첨부")
        .unwrap();
    assert_eq!(moved.task.id, 2);
    assert_eq!(moved.task.attachments, first.task.attachments);
    assert!(report.problems.is_empty());
    assert!(store.root().join(&moved.task.attachments[0]).is_file());
    // Files added later go to the folder the task already has.
    assert_eq!(attach::dir_of(&moved.task), attach::dir_of(&first.task));
}

#[test]
fn an_old_number_names_the_new_one() {
    let (_dir, store) = store();
    put(
        &store,
        "tasks/0001-a.md",
        &text(1, UID_A, "먼저", EARLY, EARLY, ""),
    );
    put(
        &store,
        "tasks/0001-b.md",
        &text(1, UID_B, "나중", LATE, LATE, ""),
    );
    put(
        &store,
        "tasks/0007-c.md",
        &text(7, UID_C, "혼자", LATE, LATE, "prev_ids:\n- 5\n"),
    );
    store.load().unwrap();
    // Number 1 still exists: the command runs, and the caller can ask who else had it.
    assert_eq!(store.get(1).unwrap().0.task.title, "먼저");
    assert_eq!(store.renumbered_from(1).unwrap(), [(8, "나중".to_string())]);
    // Number 5 is gone: the error names the new number instead of acting on it.
    let edit = TaskEdit {
        title: Some("x".into()),
        ..Default::default()
    };
    for error in [
        store.get(5).unwrap_err(),
        store.edit(5, edit, at(LATE)).unwrap_err(),
        store.remove(5, at(LATE)).unwrap_err(),
    ] {
        assert!(
            matches!(&error, Error::TaskRenumbered { old: 5, id: 7, title } if title == "혼자"),
            "{error:?}"
        );
        assert_eq!(error.kind(), "TaskRenumbered");
    }
    assert!(matches!(store.get(99), Err(Error::TaskNotFound(99))));
}

// ---- Step 2: copies ----

#[test]
fn the_copy_edited_last_wins_and_the_other_is_archived() {
    let (_dir, store) = store();
    let old = text(
        1,
        UID_A,
        "Mac에서 고침",
        EARLY,
        EARLY,
        "links:\n- https://example.com/mac\n",
    );
    let new = text(
        1,
        UID_A,
        "휴대폰에서 고침",
        EARLY,
        LATE,
        "links:\n- https://example.com/phone\nattachments:\n- attachments/0001-aaaaaaaa/p.png\n",
    );
    put(&store, "tasks/0001-할-일.md", &old);
    put(&store, "tasks/0001-할-일.sync-12345678.md", &new);

    let report = store.load().unwrap();
    assert_eq!(report.tasks.len(), 1);
    let task = &report.tasks[0];
    assert_eq!(task.file, "tasks/0001-할-일.md");
    assert_eq!(task.task.title, "휴대폰에서 고침");
    assert_eq!(task.task.updated, at(LATE));
    assert_eq!(
        task.task.links,
        ["https://example.com/phone", "https://example.com/mac"]
    );
    assert_eq!(task.task.attachments, ["attachments/0001-aaaaaaaa/p.png"]);
    assert_eq!(names(&store, "tasks"), ["0001-할-일.md"]);

    let archived = names(&store, &format!("conflicts/{UID_A}"));
    assert_eq!(archived.len(), 1);
    assert_eq!(
        archived[0],
        format!("20261205T010000Z-{}.md", &sha256_hex(old.as_bytes())[..8])
    );
    assert_eq!(
        fs::read_to_string(
            store
                .root()
                .join(format!("conflicts/{UID_A}/{}", archived[0]))
        )
        .unwrap(),
        old
    );
    assert_eq!(
        store.take_reconciled(),
        [Reconciled::Merged {
            uid: UID_A.into(),
            id: 1,
            title: "휴대폰에서 고침".into(),
            files: vec![format!("conflicts/{UID_A}/{}", archived[0])],
        }]
    );
    // The archive is not read as tasks, and a second run changes nothing.
    let after = snapshot(store.root());
    assert_eq!(store.load().unwrap().tasks.len(), 1);
    assert_eq!(snapshot(store.root()), after);
}

#[test]
fn the_winner_does_not_depend_on_file_names() {
    let a = text(1, UID_A, "가", EARLY, LATE, "");
    let b = text(1, UID_A, "나", EARLY, LATE, "");
    let mut results = Vec::new();
    for (first, second) in [(&a, &b), (&b, &a)] {
        let (_dir, store) = store();
        put(&store, "tasks/0001-x.md", first);
        put(&store, "tasks/0001-y.md", second);
        let report = store.load().unwrap();
        assert_eq!(names(&store, "tasks"), ["0001-x.md"]);
        results.push((
            report.tasks[0].task.title.clone(),
            names(&store, &format!("conflicts/{UID_A}")),
        ));
    }
    assert_eq!(results[0], results[1]);
}

#[test]
fn identical_copies_leave_one_file_and_no_archive() {
    let (_dir, store) = store();
    let same = text(1, UID_A, "같음", EARLY, EARLY, "");
    put(&store, "tasks/0001-같음.md", &same);
    put(&store, "tasks/0001-같음.sync-12345678.md", &same);
    assert_eq!(store.load().unwrap().tasks.len(), 1);
    assert_eq!(names(&store, "tasks"), ["0001-같음.md"]);
    assert!(!store.root().join("conflicts").exists());
    assert!(store.take_reconciled().is_empty());
}

#[test]
fn copies_that_got_different_numbers_become_one_task() {
    // Two devices renumbered the same task apart: one gave it 3, the other 4. Task 4 of the
    // other device is a different task.
    let (_dir, store) = store();
    put(
        &store,
        "tasks/0003-x.md",
        &text(3, UID_A, "같은 할 일", EARLY, EARLY, "prev_ids:\n- 2\n"),
    );
    put(
        &store,
        "tasks/0004-x.md",
        &text(4, UID_A, "같은 할 일", EARLY, EARLY, "prev_ids:\n- 2\n"),
    );
    put(
        &store,
        "tasks/0004-y.md",
        &text(4, UID_B, "다른 할 일", LATE, LATE, ""),
    );
    let report = store.load().unwrap();
    assert_eq!(report.tasks.len(), 2);
    let ids: Vec<u32> = report.tasks.iter().map(|s| s.task.id).collect();
    assert_eq!(
        ids.iter().collect::<std::collections::HashSet<_>>().len(),
        2
    );
    let merged = report.tasks.iter().find(|s| s.task.uid == UID_A).unwrap();
    // The number the losing copy had is remembered.
    assert!(merged.task.prev_ids.contains(&2));
    assert_eq!(merged.task.prev_ids.len(), 2);
    assert!(
        merged
            .file
            .starts_with(&format!("tasks/{:04}-", merged.task.id))
    );
}

// ---- Step 3: trash ----

fn listed_and_trashed(
    updated: &str,
    trashed: Option<&str>,
    title_in_trash: &str,
) -> (tempfile::TempDir, Store) {
    let (dir, store) = store();
    put(
        &store,
        "tasks/0001-a.md",
        &text(1, UID_A, "목록의 제목", EARLY, updated, ""),
    );
    let mark = trashed
        .map(|at| format!("trashed: {at}\n"))
        .unwrap_or_default();
    put(
        &store,
        "trash/tasks/0001-a.md",
        &text(1, UID_A, title_in_trash, EARLY, EARLY, &mark),
    );
    (dir, store)
}

#[test]
fn a_task_edited_after_it_was_trashed_stays_in_the_list() {
    let (_dir, store) = listed_and_trashed(LATE, Some("2026-12-05T10:30:00+09:00"), "예전 제목");
    assert_eq!(store.load().unwrap().tasks[0].task.title, "목록의 제목");
    assert!(store.trashed().unwrap().tasks.is_empty());
    assert_eq!(names(&store, &format!("conflicts/{UID_A}")).len(), 1);
    assert_eq!(
        store.take_reconciled(),
        [Reconciled::KeptAfterTrash {
            uid: UID_A.into(),
            id: 1,
            title: "목록의 제목".into()
        }]
    );
}

#[test]
fn a_task_trashed_after_it_was_edited_stays_in_the_trash() {
    let (_dir, store) = listed_and_trashed(LATE, Some("2026-12-05T12:00:00+09:00"), "예전 제목");
    assert!(store.load().unwrap().tasks.is_empty());
    assert_eq!(store.trashed().unwrap().tasks[0].task.title, "예전 제목");
    // The edit is not lost.
    let archived = store.conflicts().unwrap();
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].task.title, "목록의 제목");
    assert_eq!(
        store.take_reconciled(),
        [Reconciled::TrashedAfterEdit {
            uid: UID_A.into(),
            id: 1,
            title: "예전 제목".into()
        }]
    );
}

#[test]
fn an_unknown_trash_time_keeps_the_task_in_the_list() {
    let (_dir, store) = listed_and_trashed(EARLY, None, "목록의 제목");
    assert_eq!(store.load().unwrap().tasks.len(), 1);
    assert!(store.trashed().unwrap().tasks.is_empty());
    // Both sides had the same content: nothing to archive.
    assert!(!store.root().join("conflicts").exists());
}

#[test]
fn the_same_content_on_both_sides_is_dropped_from_the_list_quietly() {
    let (_dir, store) = listed_and_trashed(EARLY, Some(LATE), "목록의 제목");
    assert!(store.load().unwrap().tasks.is_empty());
    assert_eq!(store.trashed().unwrap().tasks.len(), 1);
    assert!(!store.root().join("conflicts").exists());
    assert!(store.take_reconciled().is_empty());
}

#[test]
fn a_purged_task_that_comes_back_is_an_ordinary_task() {
    let (_dir, store) = store();
    put(
        &store,
        "tasks/0001-a.md",
        &text(1, UID_A, "다시 올라옴", EARLY, LATE, ""),
    );
    assert_eq!(store.load().unwrap().tasks.len(), 1);
    assert!(store.take_reconciled().is_empty());
}

#[test]
fn two_trashed_copies_that_differ_only_in_the_trash_time_are_one() {
    let (_dir, store) = store();
    put(
        &store,
        "trash/tasks/0001-a.md",
        &text(1, UID_A, "A", EARLY, EARLY, &format!("trashed: {EARLY}\n")),
    );
    put(
        &store,
        "trash/tasks/0001-a.sync-12345678.md",
        &text(1, UID_A, "A", EARLY, EARLY, &format!("trashed: {LATE}\n")),
    );
    let trashed = store.trashed().unwrap().tasks;
    assert_eq!(trashed.len(), 1);
    assert_eq!(trashed[0].task.trashed, Some(at(LATE)));
    assert_eq!(names(&store, "trash/tasks"), ["0001-a.md"]);
    assert!(!store.root().join("conflicts").exists());
}

#[test]
fn attachments_follow_the_side_that_stays() {
    let (dir, store) = store();
    let image = dir.path().join("a.png");
    fs::write(&image, b"png").unwrap();
    let added = store
        .add(
            NewTask {
                title: "첨부".into(),
                attach: vec![image],
                ..Default::default()
            },
            at(EARLY),
        )
        .unwrap();
    let live = fs::read_to_string(store.root().join(&added.file)).unwrap();
    store.remove(1, at("2026-12-05T10:30:00+09:00")).unwrap();
    let path = &added.task.attachments[0];
    assert!(!store.root().join(path).exists());
    // Another device edited the task after that.
    put(
        &store,
        &added.file,
        &live.replace(&format!("updated: {EARLY}"), &format!("updated: {LATE}")),
    );
    let report = store.load().unwrap();
    assert_eq!(report.tasks.len(), 1);
    assert!(report.problems.is_empty());
    assert!(store.root().join(path).is_file());
}

#[test]
fn folders_no_task_points_to_are_kept() {
    let (_dir, store) = store();
    let orphan = put(&store, "attachments/0009-deadbeef/keep.png", "png");
    put(
        &store,
        "tasks/0001-a.md",
        &text(1, UID_A, "A", EARLY, EARLY, ""),
    );
    put(
        &store,
        "tasks/0001-b.md",
        &text(1, UID_B, "B", LATE, LATE, ""),
    );
    store.load().unwrap();
    assert!(orphan.is_file());
}

// ---- Interrupted runs ----

#[test]
fn a_merge_stopped_after_archiving_finishes_the_same_way() {
    let old = text(1, UID_A, "예전", EARLY, EARLY, "");
    let new = text(1, UID_A, "최신", EARLY, LATE, "");
    let (_a, whole) = store();
    put(&whole, "tasks/0001-a.md", &old);
    put(&whole, "tasks/0001-a.sync-12345678.md", &new);
    whole.load().unwrap();

    // The other run stopped right after the losing copy was archived.
    let (_b, stopped) = store();
    put(&stopped, "tasks/0001-a.md", &old);
    put(&stopped, "tasks/0001-a.sync-12345678.md", &new);
    conflicts::save_copy(stopped.root(), UID_A, at(EARLY), old.as_bytes()).unwrap();
    stopped.load().unwrap();
    assert_eq!(snapshot(stopped.root()), snapshot(whole.root()));
}

#[test]
fn a_renumbering_stopped_after_the_rename_finishes() {
    let (_dir, store) = store();
    put(
        &store,
        "tasks/0001-a.md",
        &text(1, UID_A, "먼저", EARLY, EARLY, ""),
    );
    // Renamed for number 2, content not rewritten yet.
    put(
        &store,
        "tasks/0002-b.md",
        &text(1, UID_B, "나중", LATE, LATE, ""),
    );
    let report = store.load().unwrap();
    let later = report
        .tasks
        .iter()
        .find(|s| s.task.title == "나중")
        .unwrap();
    assert_eq!((later.task.id, later.file.as_str()), (2, "tasks/0002-b.md"));
    assert_eq!(later.task.prev_ids, [1]);
    assert_eq!(names(&store, "tasks"), ["0001-a.md", "0002-b.md"]);
}

#[test]
fn a_removal_stopped_before_the_listed_file_was_deleted_finishes() {
    let (_dir, store) = store();
    let live = text(1, UID_A, "A", EARLY, EARLY, "");
    put(&store, "tasks/0001-a.md", &live);
    put(
        &store,
        "trash/tasks/0001-a.md",
        &live.replace("---\n본문", &format!("trashed: {LATE}\n---\n본문")),
    );
    assert!(store.load().unwrap().tasks.is_empty());
    assert_eq!(store.trashed().unwrap().tasks.len(), 1);
    assert!(!store.root().join("conflicts").exists());
}
