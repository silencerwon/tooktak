//! The door a phone app uses, driven the way Kotlin drives it. The remote side is a folder
//! on disk (`DirRemote`), so nothing here needs an account or the network.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use tooktak_core::Store;
use tooktak_drive::SyncError;
use tooktak_drive::dir::{DirRemote, PREFIX};
use tooktak_drive::record::Record;
use tooktak_drive::sync::note_error;
use tooktak_mobile::{
    DueChange, DueState, MobileError, SyncProgress, TaskInput, TaskStatus, Tooktak, fill_parse,
    fill_prompt, resolve_date,
};

struct Phone {
    dir: tempfile::TempDir,
    app: Arc<Tooktak>,
}

impl Phone {
    fn new() -> Phone {
        let dir = tempfile::tempdir().unwrap();
        let app = Tooktak::open(path(&dir, "store"), path(&dir, "state")).unwrap();
        Phone { dir, app }
    }

    fn store(&self) -> std::path::PathBuf {
        self.dir.path().join("store")
    }

    fn connect(&self, remote: &Path) -> tooktak_mobile::SyncReport {
        let id = format!("{PREFIX}{}", remote.display());
        self.app
            .connect_with(&id, "Tooktak", &mut DirRemote::new(remote), &Quiet)
            .unwrap()
    }

    fn sync(&self, remote: &Path) -> tooktak_mobile::SyncReport {
        self.app
            .sync_with(&mut DirRemote::new(remote), &Quiet)
            .unwrap()
    }
}

fn path(dir: &tempfile::TempDir, name: &str) -> String {
    dir.path().join(name).to_string_lossy().into_owned()
}

struct Quiet;

impl SyncProgress for Quiet {
    fn on_progress(&self, _done: u32, _total: u32) {}
}

#[derive(Default)]
struct Counting(AtomicU32);

impl SyncProgress for Counting {
    fn on_progress(&self, _done: u32, _total: u32) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

fn titled(title: &str) -> TaskInput {
    TaskInput {
        title: Some(title.into()),
        ..TaskInput::default()
    }
}

fn titles(rows: &[tooktak_mobile::TaskRow]) -> Vec<&str> {
    rows.iter().map(|row| row.title.as_str()).collect()
}

#[test]
fn opening_makes_the_store_folder() {
    let phone = Phone::new();
    assert!(phone.store().join("tasks").is_dir());
    assert!(phone.app.list(false).unwrap().is_empty());
    assert!(phone.app.list(true).unwrap().is_empty());
    assert!(phone.app.trashed().unwrap().is_empty());
}

#[test]
fn the_list_is_in_the_order_of_the_core_and_finished_tasks_are_apart() {
    let phone = Phone::new();
    for title in ["하나", "둘", "셋"] {
        phone.app.add(titled(title)).unwrap();
    }
    // New tasks go to the end of the order.
    assert_eq!(
        titles(&phone.app.list(false).unwrap()),
        ["하나", "둘", "셋"]
    );

    let done = phone.app.set_status(2, TaskStatus::Done).unwrap();
    assert_eq!(done.status, TaskStatus::Done);
    assert_eq!(titles(&phone.app.list(false).unwrap()), ["하나", "셋"]);
    assert_eq!(titles(&phone.app.list(true).unwrap()), ["둘"]);

    phone.app.set_status(2, TaskStatus::Todo).unwrap();
    assert_eq!(
        titles(&phone.app.list(false).unwrap()),
        ["하나", "셋", "둘"]
    );
    assert!(phone.app.list(true).unwrap().is_empty());
}

#[test]
fn a_missing_number_is_not_found() {
    let phone = Phone::new();
    for result in [
        phone.app.set_status(7, TaskStatus::Done).map(|_| ()),
        phone.app.show(7).map(|_| ()),
        phone.app.remove(7).map(|_| ()),
        phone.app.edit(7, titled("x")).map(|_| ()),
    ] {
        assert!(
            matches!(result, Err(MobileError::NotFound { .. })),
            "{result:?}"
        );
    }
}

#[test]
fn the_due_state_comes_from_the_core() {
    let phone = Phone::new();
    let due = |value: &str| TaskInput {
        due: Some(DueChange::Set {
            value: value.into(),
        }),
        ..titled(value)
    };
    assert_eq!(
        phone.app.add(titled("없음")).unwrap().due_state,
        DueState::None
    );
    let past = phone.app.add(due("2020-01-01")).unwrap();
    assert_eq!(past.due_state, DueState::Overdue);
    assert_eq!(past.due.as_deref(), Some("2020-01-01"));
    assert_eq!(
        phone.app.add(due("today")).unwrap().due_state,
        DueState::Today
    );
    assert_eq!(
        phone.app.add(due("2999-01-01 09:30")).unwrap().due_state,
        DueState::Later
    );
}

#[test]
fn adding_copies_the_attachment_and_keeps_the_source_text() {
    let phone = Phone::new();
    let picture = phone.dir.path().join("shared.jpg");
    fs::write(&picture, b"jpeg").unwrap();
    let note = phone.dir.path().join("note.pdf");
    fs::write(&note, b"pdf").unwrap();
    let row = phone
        .app
        .add(TaskInput {
            detail: Some("11월분".into()),
            source_text: Some("관리비 187,430원을 12월 15일까지 납부 바랍니다.".into()),
            attach: vec![
                picture.to_string_lossy().into_owned(),
                note.to_string_lossy().into_owned(),
            ],
            ..titled("관리비 납부")
        })
        .unwrap();
    assert_eq!(row.id, 1);
    assert!(row.has_attachments);
    // The shared file stays where it was.
    assert!(picture.is_file());

    let detail = phone.app.show(1).unwrap();
    assert_eq!(detail.row, row);
    assert_eq!(detail.detail.trim(), "11월분");
    assert_eq!(
        detail.source_text.as_deref().map(str::trim),
        Some("관리비 187,430원을 12월 15일까지 납부 바랍니다.")
    );
    let names: Vec<(&str, bool, bool)> = detail
        .attachments
        .iter()
        .map(|a| (a.name.as_str(), a.present, a.is_image))
        .collect();
    assert_eq!(
        names,
        [("shared.jpg", true, true), ("note.pdf", true, false)]
    );
    for attachment in &detail.attachments {
        assert!(Path::new(&attachment.path).starts_with(phone.store()));
        assert!(Path::new(&attachment.path).is_file());
    }

    // An attachment that has not arrived yet is told apart.
    fs::remove_file(&detail.attachments[0].path).unwrap();
    assert!(!phone.app.show(1).unwrap().attachments[0].present);
}

#[test]
fn bad_input_is_invalid() {
    let phone = Phone::new();
    let bad_due = TaskInput {
        due: Some(DueChange::Set {
            value: "언젠가".into(),
        }),
        ..titled("제목")
    };
    let missing = TaskInput {
        attach: vec!["/no/such/file.jpg".into()],
        ..titled("제목")
    };
    for input in [
        TaskInput::default(),
        titled("   "),
        titled(&"가".repeat(201)),
        bad_due,
        missing,
    ] {
        let result = phone.app.add(input);
        assert!(
            matches!(result, Err(MobileError::Invalid { .. })),
            "{result:?}"
        );
    }
    assert!(phone.app.list(false).unwrap().is_empty());
}

#[test]
fn an_edit_changes_only_what_it_holds() {
    let phone = Phone::new();
    phone
        .app
        .add(TaskInput {
            detail: Some("상세".into()),
            due: Some(DueChange::Set {
                value: "2999-12-15".into(),
            }),
            ..titled("처음")
        })
        .unwrap();

    let row = phone.app.edit(1, titled("고침")).unwrap();
    assert_eq!(
        (row.title.as_str(), row.due.as_deref()),
        ("고침", Some("2999-12-15"))
    );
    assert_eq!(phone.app.show(1).unwrap().detail.trim(), "상세");

    let keep = TaskInput {
        detail: Some("새 상세".into()),
        due: Some(DueChange::Keep),
        ..TaskInput::default()
    };
    assert_eq!(
        phone.app.edit(1, keep).unwrap().due.as_deref(),
        Some("2999-12-15")
    );
    assert_eq!(phone.app.show(1).unwrap().detail.trim(), "새 상세");

    let set = TaskInput {
        due: Some(DueChange::Set {
            value: "2999-12-20 18:00".into(),
        }),
        ..TaskInput::default()
    };
    let due = phone.app.edit(1, set).unwrap().due.unwrap();
    assert!(due.starts_with("2999-12-20T18:00:00"), "{due}");

    let clear = TaskInput {
        due: Some(DueChange::Clear),
        status: Some(TaskStatus::Doing),
        ..TaskInput::default()
    };
    let row = phone.app.edit(1, clear).unwrap();
    assert_eq!(
        (row.due, row.status, row.title.as_str()),
        (None, TaskStatus::Doing, "고침")
    );
}

#[test]
fn a_removed_task_is_in_the_trash_until_it_is_restored() {
    let phone = Phone::new();
    let picture = phone.dir.path().join("a.png");
    fs::write(&picture, b"png").unwrap();
    phone
        .app
        .add(TaskInput {
            attach: vec![picture.to_string_lossy().into_owned()],
            ..titled("지울 것")
        })
        .unwrap();
    phone.app.add(titled("남을 것")).unwrap();

    assert_eq!(phone.app.remove(1).unwrap().title, "지울 것");
    assert_eq!(titles(&phone.app.list(false).unwrap()), ["남을 것"]);
    assert_eq!(titles(&phone.app.trashed().unwrap()), ["지울 것"]);

    assert_eq!(phone.app.restore(1).unwrap().id, 1);
    assert!(phone.app.trashed().unwrap().is_empty());
    assert_eq!(phone.app.list(false).unwrap().len(), 2);
    let detail = phone.app.show(1).unwrap();
    assert!(detail.attachments[0].present);
}

/// SC-015: what this door registers, the core reads without a problem.
#[test]
fn fifty_registered_tasks_are_read_by_the_core() {
    let phone = Phone::new();
    for n in 1..=50 {
        let input = TaskInput {
            detail: Some(format!("상세 {n}")),
            due: (n % 3 == 0).then(|| DueChange::Set {
                value: "2999-01-01".into(),
            }),
            source_text: (n % 5 == 0).then(|| format!("원문 {n}")),
            ..titled(&format!("할 일 {n}"))
        };
        assert_eq!(phone.app.add(input).unwrap().id, n);
    }
    let report = Store::open(phone.store()).unwrap().load().unwrap();
    assert_eq!(report.tasks.len(), 50);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let mut uids: Vec<&str> = report.tasks.iter().map(|s| s.task.uid.as_str()).collect();
    uids.sort();
    uids.dedup();
    assert_eq!(uids.len(), 50);
}

#[test]
fn the_status_before_connecting_counts_unreadable_files() {
    let phone = Phone::new();
    phone.app.add(titled("하나")).unwrap();
    fs::write(
        phone.store().join("tasks/broken.md"),
        "---\ntitle: [\n---\n",
    )
    .unwrap();
    let status = phone.app.status();
    assert!(!status.connected);
    assert_eq!(status.unreadable, 1);
    assert_eq!(
        (status.to_upload, status.last_sync, status.needs_sign_in),
        (0, None, false)
    );
    // The readable task is still listed.
    assert_eq!(phone.app.list(false).unwrap().len(), 1);
}

#[test]
fn syncing_before_connecting_is_refused() {
    let phone = Phone::new();
    let remote = tempfile::tempdir().unwrap();
    let result = phone
        .app
        .sync_with(&mut DirRemote::new(remote.path()), &Quiet);
    assert!(
        matches!(result, Err(MobileError::Invalid { .. })),
        "{result:?}"
    );
    let result = phone.app.sync("no-token".into(), Box::new(Quiet));
    assert!(
        matches!(result, Err(MobileError::Invalid { .. })),
        "{result:?}"
    );
}

#[test]
fn two_devices_meet_through_the_remote_folder() {
    let remote = tempfile::tempdir().unwrap();
    let mac = Phone::new();
    let phone = Phone::new();
    mac.app.add(titled("Mac에서 등록")).unwrap();

    let progress = Counting::default();
    let id = format!("{PREFIX}{}", remote.path().display());
    let report = mac
        .app
        .connect_with(
            &id,
            "Tooktak",
            &mut DirRemote::new(remote.path()),
            &progress,
        )
        .unwrap();
    assert_eq!((report.uploaded, report.failed), (1, 0));
    assert!(progress.0.load(Ordering::Relaxed) > 0);

    let report = phone.connect(remote.path());
    assert_eq!((report.downloaded, report.uploaded), (1, 0));
    assert_eq!(titles(&phone.app.list(false).unwrap()), ["Mac에서 등록"]);

    // A change on the phone is waiting until the next synchronization.
    phone.app.set_status(1, TaskStatus::Done).unwrap();
    phone.app.add(titled("휴대폰에서 등록")).unwrap();
    let status = phone.app.status();
    assert!(status.connected);
    assert_eq!(status.to_upload, 2);
    assert!(status.last_sync.is_some());

    assert_eq!(phone.sync(remote.path()).uploaded, 2);
    assert_eq!(phone.app.status().to_upload, 0);
    assert_eq!(mac.sync(remote.path()).downloaded, 2);
    assert_eq!(titles(&mac.app.list(false).unwrap()), ["휴대폰에서 등록"]);
    assert_eq!(titles(&mac.app.list(true).unwrap()), ["Mac에서 등록"]);
}

#[test]
fn a_number_taken_on_both_devices_is_told() {
    let remote = tempfile::tempdir().unwrap();
    let mac = Phone::new();
    let phone = Phone::new();
    mac.connect(remote.path());
    phone.connect(remote.path());

    mac.app.add(titled("Mac의 1번")).unwrap();
    phone.app.add(titled("휴대폰의 1번")).unwrap();
    mac.sync(remote.path());
    let report = phone.sync(remote.path());
    let notices = report.notices.join("\n");
    assert!(notices.contains("번호가 겹쳐서"), "{notices}");
    assert!(notices.contains("1에서 2(으)로 바꿈"), "{notices}");
    assert_eq!(phone.app.list(false).unwrap().len(), 2);
    // Told once.
    assert!(phone.sync(remote.path()).notices.is_empty());
}

#[test]
fn disconnecting_keeps_the_tasks() {
    let remote = tempfile::tempdir().unwrap();
    let phone = Phone::new();
    phone.app.add(titled("남는 할 일")).unwrap();
    phone.connect(remote.path());
    assert!(phone.app.status().connected);

    phone.app.disconnect().unwrap();
    assert!(!phone.app.status().connected);
    assert_eq!(titles(&phone.app.list(false).unwrap()), ["남는 할 일"]);
    // Disconnecting twice is not an error.
    phone.app.disconnect().unwrap();
}

#[test]
fn a_refused_token_asks_for_a_new_sign_in() {
    let remote = tempfile::tempdir().unwrap();
    let phone = Phone::new();
    phone.connect(remote.path());
    assert!(!phone.app.status().needs_sign_in);

    // What a synchronization writes when Google refuses the token.
    let root = phone.store();
    let state = phone.dir.path().join("state");
    let mut record = Record::load(&state, &root).unwrap();
    let error = SyncError::AuthRequired("토큰이 만료됨".into());
    note_error(&mut record, &error, chrono::Local::now().fixed_offset());
    record.save(&state, &root).unwrap();

    let status = phone.app.status();
    assert!(status.needs_sign_in);
    let message = status.last_error.unwrap();
    assert!(message.contains("토큰이 만료됨"), "{message}");
    // The command of the Mac is not shown on a phone.
    assert!(!message.contains("tooktak sync"), "{message}");
    assert!(matches!(MobileError::from(error), MobileError::Auth { .. }));

    // The next good synchronization clears it.
    phone.sync(remote.path());
    assert!(!phone.app.status().needs_sign_in);
}

#[test]
fn an_unreachable_remote_is_offline_and_is_remembered() {
    let phone = Phone::new();
    let remote = tempfile::tempdir().unwrap();
    phone.connect(remote.path());
    let gone = remote.path().join("gone");
    let result = phone.app.sync_with(&mut DirRemote::new(&gone), &Quiet);
    // The sentence says what to do and leaves out what the system reported.
    let plain = "Google Drive에 닿지 못함. 네트워크 연결을 확인함";
    match result {
        Err(MobileError::Offline { text }) => assert_eq!(text, plain),
        other => panic!("{other:?}"),
    }
    let status = phone.app.status();
    assert_eq!(status.last_error.as_deref(), Some(plain));
    assert!(!status.needs_sign_in);
}

#[test]
fn the_form_is_filled_from_a_reply() {
    let prompt = fill_prompt(
        "내일까지 보고서 보내 주세요".into(),
        false,
        "2026-12-08".into(),
    );
    assert!(prompt.contains("내일까지 보고서 보내 주세요"));
    assert!(prompt.contains("2026-12-08 (화요일)"));

    let reply =
        "```json\n{\"title\": \"보고서 보내기\", \"date\": \"내일까지\", \"detail\": \"\"}\n```";
    let draft = fill_parse(reply.into(), "2026-12-08".into()).unwrap();
    assert_eq!(draft.title, "보고서 보내기");
    assert_eq!(draft.date_text, "내일까지");
    assert_eq!(draft.due.as_deref(), Some("2026-12-09"));
    assert!(fill_parse("모르겠음".into(), "2026-12-08".into()).is_none());

    let resolved = resolve_date("토요일 저녁 6시".into(), "2026-12-08".into());
    assert_eq!(resolved.as_deref(), Some("2026-12-12 18:00"));
    assert_eq!(resolve_date("다음 달 말".into(), "2026-12-08".into()), None);
    assert_eq!(resolve_date("내일".into(), "오늘".into()), None);

    // What the form gets is what `add` accepts.
    let phone = Phone::new();
    let input = TaskInput {
        due: resolved.map(|value| DueChange::Set { value }),
        ..titled(&draft.title)
    };
    let due = phone.app.add(input).unwrap().due.unwrap();
    assert!(due.starts_with("2026-12-12T18:00:00"), "{due}");
}
