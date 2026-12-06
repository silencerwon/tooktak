//! Reading and writing again must not change bytes (SC-003), and a copied store must keep working (SC-005).

use std::fs;
use std::path::Path;

use tooktak_core::model::parse_timestamp;
use tooktak_core::{Due, NewTask, Store, TaskEdit, Timestamp, attach};

fn now() -> Timestamp {
    parse_timestamp("2026-12-05T10:00:00+09:00").unwrap()
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(snapshot(&path));
        } else {
            files.push((path.display().to_string(), fs::read(&path).unwrap()));
        }
    }
    files.sort();
    files
}

fn filled_store(dir: &Path) -> Store {
    let store = Store::open_or_create(dir.join("store")).unwrap();
    let image = dir.join("capture.png");
    fs::write(&image, b"img").unwrap();
    store
        .add(
            NewTask {
                title: "관리비 납부".into(),
                ..Default::default()
            },
            now(),
        )
        .unwrap();
    let full = NewTask {
        title: "확인: 예/아니오 #1".into(),
        detail: "첫 줄\n\n- 목록\n  줄 끝 공백  \n".into(),
        due: Due::parse_file("2026-12-10T18:00:00+09:00"),
        links: vec!["https://example.com/a".into()],
        attach: vec![image],
        source_text: Some("원문  \n".into()),
        ..Default::default()
    };
    store.add(full, now()).unwrap();
    store
}

#[test]
fn loading_does_not_rewrite_files_tooktak_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let store = filled_store(dir.path());
    let before = snapshot(store.root());
    store.load().unwrap();
    store.get(2).unwrap();
    assert_eq!(snapshot(store.root()), before);
}

#[test]
fn editing_keeps_unknown_keys_and_the_body() {
    let dir = tempfile::tempdir().unwrap();
    let store = filled_store(dir.path());
    let file = store.root().join(store.get(2).unwrap().0.file);
    let text = fs::read_to_string(&file).unwrap();
    let body = text.split_once("\n---\n").unwrap().1.to_string();
    let hand_edited = text.replacen("\n---\n", "\nmemo: 직접 추가\ntags:\n- 집\n- 돈\n---\n", 1);
    fs::write(&file, hand_edited).unwrap();

    let edit = TaskEdit {
        due: Some(Due::parse_file("2026-12-12")),
        ..Default::default()
    };
    store.edit(2, edit, now()).unwrap();
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("due: 2026-12-12\n"));
    assert!(
        after.contains("\nmemo: 직접 추가\ntags:\n- 집\n- 돈\n---\n"),
        "{after}"
    );
    assert_eq!(after.split_once("\n---\n").unwrap().1, body);

    let once = fs::read(&file).unwrap();
    store.load().unwrap();
    assert_eq!(fs::read(&file).unwrap(), once);
}

#[test]
fn a_copied_store_works_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let store = filled_store(dir.path());
    let elsewhere = tempfile::tempdir().unwrap();
    let copy_root = elsewhere.path().join("moved/store");
    copy_dir(store.root(), &copy_root);

    let original = store.load().unwrap();
    let copy = Store::open(&copy_root).unwrap();
    let copied = copy.load().unwrap();
    assert_eq!(copied.tasks, original.tasks);
    assert!(copied.problems.is_empty());
    for stored in &copied.tasks {
        for path in stored
            .task
            .attachments
            .iter()
            .chain(&stored.task.source_text)
        {
            assert!(attach::exists(&copy_root, path), "{path}");
        }
    }
    let folder = fs::read_dir(copy_root.join("attachments"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("0002")
        })
        .unwrap();
    assert_eq!(
        fs::read(folder.join("source.txt")).unwrap(),
        "원문  \n".as_bytes()
    );
}
