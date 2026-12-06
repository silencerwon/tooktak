use super::*;
use crate::model::parse_timestamp;

const UID: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const EARLY: &str = "2026-12-05T10:00:00+09:00";
const LATE: &str = "2026-12-05T11:00:00+09:00";
const NOW: &str = "2026-12-07T09:00:00+09:00";

fn at(raw: &str) -> Timestamp {
    parse_timestamp(raw).unwrap()
}

fn text(id: u32, uid: &str, title: &str, updated: &str, extra: &str) -> String {
    format!(
        "---\ntooktak: 1\nid: {id}\nuid: {uid}\ntitle: {title}\nstatus: todo\norder: {id}\n\
         created: {EARLY}\nupdated: {updated}\n{extra}---\n본문 {title}\n"
    )
}

fn put(store: &Store, relative: &str, content: &str) {
    let path = store.root().join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// A store where task 1 was edited on two devices: the later edit won.
fn diverged() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_or_create(dir.path().join("store")).unwrap();
    put(
        &store,
        "tasks/0001-a.md",
        &text(1, UID, "Mac에서 고침", EARLY, ""),
    );
    put(
        &store,
        "tasks/0001-a.sync-12345678.md",
        &text(1, UID, "휴대폰에서 고침", LATE, "due: 2026-12-20\n"),
    );
    store.load().unwrap();
    store.take_reconciled();
    (dir, store)
}

#[test]
fn lists_copies_with_the_task_they_belong_to() {
    let (_dir, store) = diverged();
    let all = store.conflicts().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(store.conflict_count(), 1);
    let copy = &all[0];
    assert_eq!(copy.name, "1.1");
    assert_eq!(copy.uid, UID);
    assert_eq!(copy.task.title, "Mac에서 고침");
    assert_eq!(copy.task.updated, at(EARLY));
    let current = &copy.current.as_ref().unwrap().task;
    assert_eq!(current.title, "휴대폰에서 고침");
    assert_eq!(differing(&copy.task, current), ["title", "due", "detail"]);
    assert_eq!(store.conflict(" 1.1 ").unwrap(), *copy);
    assert!(matches!(store.conflict("1.2"), Err(Error::ConflictNotFound(name)) if name == "1.2"));
}

#[test]
fn restoring_swaps_the_copy_with_the_task() {
    let (_dir, store) = diverged();
    let (restored, exchanged) = store.restore_conflict("1.1", at(NOW)).unwrap();
    assert_eq!(restored.task.title, "Mac에서 고침");
    assert_eq!(restored.task.due, None);
    assert_eq!(restored.task.id, 1);
    assert_eq!(restored.task.updated, at(NOW));
    assert_eq!(exchanged.as_deref(), Some("1.1"));

    let all = store.conflicts().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].task.title, "휴대폰에서 고침");
    // The restored task is the newest copy now: loading again keeps it.
    let tasks = store.load().unwrap().tasks;
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].task.title, "Mac에서 고침");
    assert!(store.take_reconciled().is_empty());
}

#[test]
fn removing_needs_the_name_and_leaves_the_task() {
    let (_dir, store) = diverged();
    assert!(store.remove_conflict("9.9").is_err());
    assert_eq!(store.conflict_count(), 1);
    assert_eq!(
        store.remove_conflict("1.1").unwrap().task.title,
        "Mac에서 고침"
    );
    assert_eq!(store.conflict_count(), 0);
    assert!(!store.root().join(DIR).join(UID).exists());
    assert_eq!(store.load().unwrap().tasks[0].task.title, "휴대폰에서 고침");
    assert_eq!(store.remove_all_conflicts().unwrap(), 0);
}

#[test]
fn copies_of_a_task_that_is_gone_are_kept_and_can_come_back() {
    let (_dir, store) = diverged();
    fs::remove_file(store.root().join("tasks/0001-a.md")).unwrap();
    put(
        &store,
        "tasks/0001-b.md",
        &text(
            1,
            "bbbbbbbb-0000-4000-8000-000000000002",
            "다른 할 일",
            EARLY,
            "",
        ),
    );
    let all = store.conflicts().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].name, "?aaaaaaaa.1");
    assert!(all[0].current.is_none());

    // Its number was taken meanwhile, so it gets the next one.
    let (restored, exchanged) = store.restore_conflict("?aaaaaaaa.1", at(NOW)).unwrap();
    assert_eq!(exchanged, None);
    assert_eq!(restored.task.id, 2);
    assert_eq!(restored.task.prev_ids, [1]);
    assert_eq!(restored.task.uid, UID);
    assert_eq!(store.conflict_count(), 0);
    assert_eq!(store.load().unwrap().tasks.len(), 2);
}

#[test]
fn purging_a_task_deletes_its_archive() {
    let (_dir, store) = diverged();
    store.remove(1, at(NOW)).unwrap();
    assert_eq!(store.conflict_count(), 1);
    assert_eq!(store.conflicts().unwrap()[0].name, "1.1");
    store.purge(1).unwrap();
    assert_eq!(store.conflict_count(), 0);
}

#[test]
fn remove_all_deletes_every_copy() {
    let (_dir, store) = diverged();
    put(
        &store,
        "tasks/0001-a.sync-87654321.md",
        &text(1, UID, "세 번째", "2026-12-05T10:30:00+09:00", ""),
    );
    store.load().unwrap();
    assert_eq!(
        store
            .conflicts()
            .unwrap()
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["1.1", "1.2"]
    );
    assert_eq!(store.remove_all_conflicts().unwrap(), 2);
    assert!(!store.root().join(DIR).join(UID).exists());
}
