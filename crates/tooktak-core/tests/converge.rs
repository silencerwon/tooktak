//! Two devices that changed their own copy of a store reach the same store once each has
//! the other's files. See `spec.md` FR-032, FR-033 and SC-003 of feature 004.

use std::fs;
use std::path::Path;

use tooktak_core::model::parse_timestamp;
use tooktak_core::{NewTask, Store, TaskEdit, Timestamp};

fn at(raw: &str) -> Timestamp {
    parse_timestamp(raw).unwrap()
}

fn new_task(title: &str) -> NewTask {
    NewTask {
        title: title.into(),
        ..Default::default()
    }
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Gives `to` every file of `from` it lacks. A file both have with different content arrives
/// beside the local one, the way synchronization delivers it.
fn deliver(from: &Path, to: &Path) {
    fn walk(root: &Path, dir: &Path, to: &Path) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let relative = path.strip_prefix(root).unwrap();
            if path.is_dir() {
                walk(root, &path, to);
                continue;
            }
            let target = to.join(relative);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            let bytes = fs::read(&path).unwrap();
            match fs::read(&target) {
                Ok(current) if current == bytes => {}
                Ok(_) => {
                    let name = target.file_name().unwrap().to_string_lossy().into_owned();
                    let beside = name.replacen(".md", ".sync-00000000.md", 1);
                    fs::write(target.with_file_name(beside), bytes).unwrap();
                }
                Err(_) => fs::write(target, bytes).unwrap(),
            }
        }
    }
    walk(from, from, to);
}

fn snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let relative = path.strip_prefix(root).unwrap();
                out.push((
                    relative.to_string_lossy().into_owned(),
                    fs::read(&path).unwrap(),
                ));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn two_devices() -> (tempfile::TempDir, Store, Store) {
    let dir = tempfile::tempdir().unwrap();
    let mac = Store::open_or_create(dir.path().join("mac")).unwrap();
    mac.add(new_task("기준 할 일"), at("2026-12-05T09:00:00+09:00"))
        .unwrap();
    copy_dir(mac.root(), &dir.path().join("phone"));
    let phone = Store::open(dir.path().join("phone")).unwrap();
    (dir, mac, phone)
}

/// Exchanges files and loads on both sides until nothing moves any more.
fn settle(mac: &Store, phone: &Store) {
    for _ in 0..4 {
        deliver(mac.root(), phone.root());
        deliver(phone.root(), mac.root());
        mac.load().unwrap();
        mac.trashed().unwrap();
        phone.load().unwrap();
        phone.trashed().unwrap();
    }
}

#[test]
fn tasks_registered_apart_all_stay_and_both_devices_agree() {
    let (_dir, mac, phone) = two_devices();
    mac.add(new_task("Mac에서 등록"), at("2026-12-05T10:00:00+09:00"))
        .unwrap();
    phone
        .add(new_task("휴대폰에서 등록"), at("2026-12-05T10:05:00+09:00"))
        .unwrap();
    phone
        .add(
            new_task("휴대폰에서 하나 더"),
            at("2026-12-05T10:06:00+09:00"),
        )
        .unwrap();

    deliver(mac.root(), phone.root());
    deliver(phone.root(), mac.root());
    let on_mac = mac.load().unwrap();
    phone.load().unwrap();

    let titles = |tasks: &[tooktak_core::StoredTask]| -> Vec<(u32, String)> {
        tasks
            .iter()
            .map(|s| (s.task.id, s.task.title.clone()))
            .collect()
    };
    assert_eq!(
        titles(&on_mac.tasks),
        [
            (1, "기준 할 일".to_string()),
            (2, "Mac에서 등록".to_string()),
            (3, "휴대폰에서 하나 더".to_string()),
            (4, "휴대폰에서 등록".to_string()),
        ]
    );
    assert_eq!(snapshot(mac.root()), snapshot(phone.root()));
    assert_eq!(mac.take_reconciled(), phone.take_reconciled());
}

#[test]
fn devices_that_reconciled_apart_still_agree() {
    let (_dir, mac, phone) = two_devices();
    mac.add(new_task("Mac 1"), at("2026-12-05T10:00:00+09:00"))
        .unwrap();
    phone
        .add(new_task("휴대폰 1"), at("2026-12-05T10:05:00+09:00"))
        .unwrap();
    // The Mac gets the phone's task and reconciles before the phone has seen anything; the
    // phone meanwhile registers one more with the number the Mac just handed out.
    deliver(phone.root(), mac.root());
    mac.load().unwrap();
    phone
        .add(new_task("휴대폰 2"), at("2026-12-05T10:10:00+09:00"))
        .unwrap();

    settle(&mac, &phone);
    assert_eq!(snapshot(mac.root()), snapshot(phone.root()));
    let tasks = mac.load().unwrap().tasks;
    assert_eq!(tasks.len(), 4);
    let mut ids: Vec<u32> = tasks.iter().map(|s| s.task.id).collect();
    ids.dedup();
    assert_eq!(ids.len(), 4); // Renumbering is not an edit: no copy went to the archive.
    assert!(!mac.root().join("conflicts").exists());
}

#[test]
fn a_device_that_gets_its_own_task_back_renumbered_agrees() {
    let (_dir, mac, phone) = two_devices();
    mac.add(new_task("Mac에서 등록"), at("2026-12-05T10:00:00+09:00"))
        .unwrap();
    phone
        .add(new_task("휴대폰에서 등록"), at("2026-12-05T10:05:00+09:00"))
        .unwrap();
    // The Mac reconciles first; the phone then receives its own task under the new number
    // while it still has the file with the old one.
    deliver(phone.root(), mac.root());
    mac.load().unwrap();
    deliver(mac.root(), phone.root());
    phone.load().unwrap();

    let tasks = phone.load().unwrap().tasks;
    assert_eq!(tasks.len(), 3);
    assert_eq!(tasks[2].task.prev_ids, [2]);
    assert!(!phone.root().join("conflicts").exists());
    assert_eq!(
        snapshot(mac.root().join("tasks").as_path()),
        snapshot(phone.root().join("tasks").as_path())
    );
}

#[test]
fn edits_made_apart_end_as_one_task_and_one_archived_copy() {
    let (_dir, mac, phone) = two_devices();
    let title = TaskEdit {
        title: Some("Mac에서 고친 제목".into()),
        ..Default::default()
    };
    mac.edit(1, title, at("2026-12-05T10:00:00+09:00")).unwrap();
    let detail = TaskEdit {
        detail: Some("휴대폰에서 고친 상세\n".into()),
        ..Default::default()
    };
    phone
        .edit(1, detail, at("2026-12-05T10:05:00+09:00"))
        .unwrap();

    settle(&mac, &phone);
    assert_eq!(snapshot(mac.root()), snapshot(phone.root()));
    let task = &mac.load().unwrap().tasks[0].task;
    assert_eq!(task.detail, "휴대폰에서 고친 상세\n");
    assert_eq!(task.title, "기준 할 일");
    let archived = mac.conflicts().unwrap();
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].task.title, "Mac에서 고친 제목");
}

#[test]
fn an_edit_and_a_removal_made_apart_keep_the_later_one() {
    let (_dir, mac, phone) = two_devices();
    mac.remove(1, at("2026-12-05T10:00:00+09:00")).unwrap();
    let detail = TaskEdit {
        detail: Some("삭제한 뒤에 고침\n".into()),
        ..Default::default()
    };
    phone
        .edit(1, detail, at("2026-12-05T10:05:00+09:00"))
        .unwrap();

    settle(&mac, &phone);
    assert_eq!(snapshot(mac.root()), snapshot(phone.root()));
    assert_eq!(
        mac.load().unwrap().tasks[0].task.detail,
        "삭제한 뒤에 고침\n"
    );
    assert!(mac.trashed().unwrap().tasks.is_empty());
}
