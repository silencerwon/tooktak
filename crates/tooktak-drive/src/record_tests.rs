use std::sync::OnceLock;

use tooktak_core::NewTask;
use tooktak_core::model::parse_timestamp;

use super::*;

/// One record folder for every test of this process; each test has its own store folder.
fn state() -> &'static Path {
    static STATE: OnceLock<tempfile::TempDir> = OnceLock::new();
    STATE.get_or_init(|| tempfile::tempdir().unwrap()).path()
}

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_or_create(dir.path().join("store")).unwrap();
    (dir, store)
}

fn add(store: &Store, title: &str) -> String {
    let new = NewTask {
        title: title.into(),
        ..Default::default()
    };
    let now = parse_timestamp("2026-12-07T09:00:00+09:00").unwrap();
    store.add(new, now).unwrap().file
}

#[test]
fn a_record_is_saved_outside_the_store_and_read_back() {
    let (_dir, store) = store();
    assert!(Record::load(state(), store.root()).is_none());
    let mut record = Record::new(store.root(), "folder-1", "Tooktak");
    record.last_sync = Some("2026-12-07T09:00:00+09:00".into());
    record.pending.insert("attachments/0001/a.png".into());
    record.save(state(), store.root()).unwrap();

    let path = record_path(state(), store.root());
    assert!(!path.starts_with(store.root()));
    assert_eq!(path.file_stem().unwrap().len(), 16);
    assert_eq!(Record::load(state(), store.root()), Some(record));

    Record::delete(state(), store.root()).unwrap();
    assert!(Record::load(state(), store.root()).is_none());
    Record::delete(state(), store.root()).unwrap();
}

#[test]
fn a_broken_record_is_no_record() {
    let (_dir, store) = store();
    let path = record_path(state(), store.root());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for text in ["{ not json", "{}", r#"{"store":"x","folder_id":""}"#] {
        fs::write(&path, text).unwrap();
        assert!(Record::load(state(), store.root()).is_none(), "{text}");
    }
}

#[test]
fn an_unchanged_file_is_not_read_again() {
    let (_dir, store) = store();
    let file = add(&store, "하나");
    let mut record = Record::new(store.root(), "f", "Tooktak");
    let first = scan_local(store.root(), &record).unwrap();
    assert_eq!((first.files.len(), first.hashed), (1, 1));

    record.settle(store.root(), &file, "id-1", &first.files[0].hash);
    let second = scan_local(store.root(), &record).unwrap();
    assert_eq!((second.files, second.hashed), (first.files.clone(), 0));

    fs::write(store.root().join(&file), "---\ntitle: 바뀜\n---\n").unwrap();
    let third = scan_local(store.root(), &record).unwrap();
    assert_eq!(third.hashed, 1);
    assert_ne!(third.files[0].hash, first.files[0].hash);

    // A path both sides changed is read every time until it is settled.
    record.diverge(&file, "id-1", "remote-hash");
    assert_eq!(scan_local(store.root(), &record).unwrap().hashed, 1);
}

#[test]
fn names_starting_with_a_dot_and_other_folders_are_not_listed() {
    let (_dir, store) = store();
    add(&store, "하나");
    fs::write(store.root().join("tasks/.tooktak-tmp"), "x").unwrap();
    fs::write(store.root().join("notes.md"), "x").unwrap();
    fs::create_dir_all(store.root().join(".git")).unwrap();
    fs::write(store.root().join(".git/config"), "x").unwrap();
    let scanned = scan_local(store.root(), &Record::default()).unwrap();
    assert_eq!(scanned.files.len(), 1);
}

#[test]
fn the_status_of_a_store_that_is_not_connected_says_only_that() {
    let (_dir, store) = store();
    add(&store, "하나");
    assert_eq!(status(state(), &store), Status::default());
}

#[test]
fn the_status_counts_without_the_network() {
    let (_dir, store) = store();
    let kept = add(&store, "그대로");
    let edited = add(&store, "고칠 것");
    let deleted = add(&store, "지울 것");
    let mut record = Record::new(store.root(), "f", "Tooktak");
    for file in [&kept, &edited, &deleted] {
        let hash = sha256_hex(&fs::read(store.root().join(file)).unwrap());
        record.settle(store.root(), file, "id", &hash);
    }
    record.last_sync = Some("2026-12-07T09:00:00+09:00".into());
    record.last_error = Some(LastError {
        kind: "Offline".into(),
        message: "닿지 못함".into(),
        at: "2026-12-07T09:05:00+09:00".into(),
    });
    record
        .pending
        .insert("attachments/0009/not-here.png".into());
    record.pending.insert(kept.clone());
    record.save(state(), store.root()).unwrap();

    fs::write(store.root().join(&edited), "---\ntitle: 고침\n---\n").unwrap();
    fs::remove_file(store.root().join(&deleted)).unwrap();
    add(&store, "새것");

    let status = status(state(), &store);
    assert!(status.connected);
    assert_eq!(
        status.last_sync.as_deref(),
        Some("2026-12-07T09:00:00+09:00")
    );
    assert_eq!(status.last_error.unwrap().kind, "Offline");
    // Edited, deleted and new.
    assert_eq!(status.to_upload, 3);
    // The pending file that is in the store folder by now does not count.
    assert_eq!(status.pending_attachments, 1);
    assert_eq!(status.conflicts, 0);
}
