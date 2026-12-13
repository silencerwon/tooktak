//! Two store folders synchronized through one remote folder kept in memory (User Story 5).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use tooktak_core::model::parse_timestamp;
use tooktak_core::reconcile::sha256_hex;
use tooktak_core::syncplan::RemoteFile;
use tooktak_core::{NewTask, Status, Store, TaskEdit, Timestamp};
use tooktak_drive::sync::sync_with;
use tooktak_drive::{Outcome, Record, Remote, SyncError, sync};

#[derive(Default)]
struct Fake {
    files: BTreeMap<String, (String, Vec<u8>, u32)>,
    next: u32,
    uploads: usize,
    downloads: usize,
    /// Paths whose transfer fails.
    broken: BTreeSet<String>,
    /// Content another device writes just before the next upload to this path.
    race: Option<(String, Vec<u8>)>,
    offline: bool,
    /// How many files each group of new files held.
    groups: Vec<usize>,
    /// What the user does on this device while the next upload is on its way.
    meanwhile: Option<Box<dyn FnOnce()>>,
    /// What the user does on this device while the next download is on its way.
    meanwhile_down: Option<Box<dyn FnOnce()>>,
}

impl Fake {
    fn path_of(&self, id: &str) -> String {
        self.files
            .get(id)
            .map(|file| file.0.clone())
            .unwrap_or_default()
    }

    fn put(&mut self, path: &str, bytes: &[u8]) -> String {
        self.next += 1;
        let id = format!("f{}", self.next);
        self.files
            .insert(id.clone(), (path.to_string(), bytes.to_vec(), self.next));
        id
    }

    fn at(&self, path: &str) -> Vec<&Vec<u8>> {
        self.files
            .values()
            .filter(|file| file.0 == path)
            .map(|file| &file.1)
            .collect()
    }

    fn check(&self, path: &str) -> Result<(), SyncError> {
        if self.offline {
            return Err(SyncError::Offline("test".into()));
        }
        if self.broken.contains(path) {
            return Err(SyncError::Drive(format!("{path} 실패")));
        }
        Ok(())
    }
}

impl Remote for Fake {
    fn list(&mut self) -> Result<Vec<RemoteFile>, SyncError> {
        self.check("")?;
        Ok(self
            .files
            .iter()
            .map(|(id, (path, bytes, made))| RemoteFile {
                path: path.clone(),
                id: id.clone(),
                hash: sha256_hex(bytes),
                created: format!("{made:08}"),
            })
            .collect())
    }

    fn stat(&mut self, id: &str) -> Result<Option<String>, SyncError> {
        let path = self.path_of(id);
        if let Some((_, bytes)) = self.race.take_if(|race| race.0 == path) {
            self.files.get_mut(id).unwrap().1 = bytes;
        }
        Ok(self.files.get(id).map(|file| sha256_hex(&file.1)))
    }

    fn download(&mut self, id: &str) -> Result<Vec<u8>, SyncError> {
        self.check(&self.path_of(id))?;
        self.downloads += 1;
        if let Some(act) = self.meanwhile_down.take() {
            act();
        }
        Ok(self.files[id].1.clone())
    }

    fn create(&mut self, path: &str, bytes: &[u8]) -> Result<RemoteFile, SyncError> {
        self.check(path)?;
        if let Some(act) = self.meanwhile.take() {
            act();
        }
        self.uploads += 1;
        let id = self.put(path, bytes);
        Ok(RemoteFile {
            path: path.to_string(),
            id,
            hash: sha256_hex(bytes),
            created: format!("{:08}", self.next),
        })
    }

    fn update(&mut self, id: &str, bytes: &[u8]) -> Result<String, SyncError> {
        self.check(&self.path_of(id))?;
        if let Some(act) = self.meanwhile.take() {
            act();
        }
        self.uploads += 1;
        self.files.get_mut(id).unwrap().1 = bytes.to_vec();
        Ok(sha256_hex(bytes))
    }

    fn trash(&mut self, id: &str) -> Result<(), SyncError> {
        self.check(&self.path_of(id))?;
        self.files.remove(id);
        Ok(())
    }

    fn create_many(&mut self, files: &[(String, Vec<u8>)]) -> Vec<Result<RemoteFile, SyncError>> {
        self.groups.push(files.len());
        files
            .iter()
            .map(|(path, bytes)| self.create(path, bytes))
            .collect()
    }
}

struct Device {
    _dir: tempfile::TempDir,
    store: Store,
    record: Record,
}

impl Device {
    fn new() -> Device {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_or_create(dir.path().join("store")).unwrap();
        let record = Record::new(store.root(), "root", "Tooktak");
        Device {
            _dir: dir,
            store,
            record,
        }
    }

    fn sync(&mut self, drive: &mut Fake) -> Outcome {
        sync(
            &self.store,
            drive,
            &mut self.record,
            at("2026-12-07T12:00:00+09:00"),
            false,
        )
        .unwrap()
    }

    fn add(&self, title: &str, when: &str) -> u32 {
        let new = NewTask {
            title: title.into(),
            ..Default::default()
        };
        self.store.add(new, at(when)).unwrap().task.id
    }

    fn retitle(&self, id: u32, title: &str, when: &str) {
        let edit = TaskEdit {
            title: Some(title.into()),
            ..Default::default()
        };
        self.store.edit(id, edit, at(when)).unwrap();
    }

    fn titles(&self) -> Vec<(u32, String)> {
        let tasks = self.store.load().unwrap().tasks;
        tasks
            .into_iter()
            .map(|stored| (stored.task.id, stored.task.title))
            .collect()
    }
}

fn at(text: &str) -> Timestamp {
    parse_timestamp(text).unwrap()
}

fn walk(dir: &Path, prefix: &str, into: &mut BTreeMap<String, Vec<u8>>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let entry = entry.unwrap();
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type().unwrap().is_dir() {
            walk(&entry.path(), &format!("{name}/"), into);
        } else {
            into.insert(name, fs::read(entry.path()).unwrap());
        }
    }
}

/// Every file of a store folder.
fn snapshot(device: &Device) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    walk(device.store.root(), "", &mut files);
    files
}

/// Synchronizes both devices until neither has anything left to do.
fn settle(mac: &mut Device, phone: &mut Device, drive: &mut Fake) {
    for _ in 0..3 {
        mac.sync(drive);
        phone.sync(drive);
    }
    let quiet = |out: Outcome| {
        (
            out.uploaded,
            out.downloaded,
            out.removed_local,
            out.removed_remote,
            out.kept_both,
            out.failed,
        )
    };
    assert_eq!(quiet(mac.sync(drive)), (0, 0, 0, 0, 0, 0));
    assert_eq!(quiet(phone.sync(drive)), (0, 0, 0, 0, 0, 0));
    assert_eq!(snapshot(mac), snapshot(phone));
}

fn pair() -> (Device, Device, Fake) {
    let (mut mac, mut phone, mut drive) = (Device::new(), Device::new(), Fake::default());
    mac.add("공통", "2026-12-01T09:00:00+09:00");
    settle(&mut mac, &mut phone, &mut drive);
    (mac, phone, drive)
}

#[test]
fn tasks_registered_apart_get_distinct_numbers_on_both_devices() {
    let (mut mac, mut phone, mut drive) = pair();
    mac.add("Mac에서 등록", "2026-12-05T10:00:00+09:00");
    phone.add("휴대폰에서 등록", "2026-12-05T10:05:00+09:00");
    mac.sync(&mut drive);
    let out = phone.sync(&mut drive);
    assert_eq!(out.reconciled.len(), 1);
    settle(&mut mac, &mut phone, &mut drive);
    assert_eq!(
        mac.titles(),
        [
            (1, "공통".to_string()),
            (2, "Mac에서 등록".to_string()),
            (3, "휴대폰에서 등록".to_string())
        ]
    );
}

#[test]
fn edits_made_apart_are_merged_and_the_other_copy_is_kept() {
    let (mut mac, mut phone, mut drive) = pair();
    mac.retitle(1, "Mac이 고침", "2026-12-05T10:00:00+09:00");
    phone.retitle(1, "휴대폰이 고침", "2026-12-05T10:30:00+09:00");
    mac.sync(&mut drive);
    let out = phone.sync(&mut drive);
    assert_eq!(out.kept_both, 1);
    settle(&mut mac, &mut phone, &mut drive);
    assert_eq!(mac.titles(), [(1, "휴대폰이 고침".to_string())]);
    let kept = mac.store.conflicts().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].task.title, "Mac이 고침");
    assert!(!snapshot(&mac).keys().any(|path| path.contains(".sync-")));
}

#[test]
fn a_removal_reaches_the_other_device_and_so_does_a_purge() {
    let (mut mac, mut phone, mut drive) = pair();
    mac.store
        .remove(1, at("2026-12-05T10:00:00+09:00"))
        .unwrap();
    settle(&mut mac, &mut phone, &mut drive);
    assert!(phone.titles().is_empty());
    assert_eq!(phone.store.trashed().unwrap().tasks.len(), 1);

    phone.store.purge(1).unwrap();
    settle(&mut mac, &mut phone, &mut drive);
    assert!(mac.store.trashed().unwrap().tasks.is_empty());
    assert!(drive.files.is_empty());
}

#[test]
fn an_edit_after_a_removal_elsewhere_keeps_the_task() {
    let (mut mac, mut phone, mut drive) = pair();
    mac.store
        .remove(1, at("2026-12-05T10:00:00+09:00"))
        .unwrap();
    phone.retitle(1, "삭제한 뒤에 고침", "2026-12-05T11:00:00+09:00");
    settle(&mut mac, &mut phone, &mut drive);
    assert_eq!(mac.titles(), [(1, "삭제한 뒤에 고침".to_string())]);
    assert!(mac.store.trashed().unwrap().tasks.is_empty());
}

#[test]
fn a_remote_file_that_changed_just_before_the_upload_is_not_overwritten() {
    let (mut mac, mut phone, mut drive) = pair();
    phone.retitle(1, "휴대폰이 고침", "2026-12-05T10:30:00+09:00");
    let theirs = snapshot(&phone)
        .into_iter()
        .find(|(path, _)| path.starts_with("tasks/"))
        .unwrap();
    mac.retitle(1, "Mac이 고침", "2026-12-05T10:00:00+09:00");
    drive.race = Some(theirs.clone());
    let out = mac.sync(&mut drive);
    assert_eq!(out.kept_both, 1);
    // Reconciliation merged the two copies; the phone's later edit won and went up.
    assert_eq!(mac.titles(), [(1, "휴대폰이 고침".to_string())]);
    assert_eq!(mac.store.conflicts().unwrap().len(), 1);
    settle(&mut mac, &mut phone, &mut drive);
}

#[test]
fn an_edit_made_while_the_file_goes_up_is_not_lost() {
    let (mut mac, mut phone, mut drive) = pair();
    let status = |status: Status, when: &'static str| {
        let root = mac.store.root().to_path_buf();
        move || {
            let edit = TaskEdit {
                status: Some(status),
                ..Default::default()
            };
            Store::open(root).unwrap().edit(1, edit, at(when)).unwrap();
        }
    };
    // Marked done, then undone while the first change is still being sent.
    status(Status::Done, "2026-12-05T10:00:00+09:00")();
    drive.meanwhile = Some(Box::new(status(Status::Todo, "2026-12-05T10:00:02+09:00")));
    mac.sync(&mut drive);
    // Without the edit going up, the phone would show the task as done.
    settle(&mut mac, &mut phone, &mut drive);
    assert_eq!(
        phone.store.load().unwrap().tasks[0].task.status,
        Status::Todo
    );
}

/// What the user does to task 1 of `device` while a synchronization of it is running.
fn retitling(device: &Device, title: &'static str, when: &'static str) -> Box<dyn FnOnce()> {
    let root = device.store.root().to_path_buf();
    Box::new(move || {
        let edit = TaskEdit {
            title: Some(title.into()),
            ..Default::default()
        };
        Store::open(root).unwrap().edit(1, edit, at(when)).unwrap();
    })
}

#[test]
fn an_edit_made_while_the_file_comes_down_is_not_lost() {
    let (mut mac, mut phone, mut drive) = pair();
    mac.retitle(1, "Mac이 고침", "2026-12-05T10:00:00+09:00");
    mac.sync(&mut drive);
    // The phone plans to fetch the Mac's edit; the user retitles the task meanwhile.
    drive.meanwhile_down = Some(retitling(
        &phone,
        "휴대폰이 고침",
        "2026-12-05T10:30:00+09:00",
    ));
    let out = phone.sync(&mut drive);
    assert_eq!(out.kept_both, 1);
    settle(&mut mac, &mut phone, &mut drive);
    assert_eq!(mac.titles(), [(1, "휴대폰이 고침".to_string())]);
    let kept = phone.store.conflicts().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].task.title, "Mac이 고침");
}

#[test]
fn an_edit_made_while_a_removal_comes_down_keeps_the_task() {
    let (mut mac, mut phone, mut drive) = pair();
    let other = mac.add("다른 할 일", "2026-12-05T09:00:00+09:00");
    settle(&mut mac, &mut phone, &mut drive);
    mac.store
        .remove(1, at("2026-12-05T10:00:00+09:00"))
        .unwrap();
    mac.retitle(other, "Mac이 고침", "2026-12-05T10:00:00+09:00");
    mac.sync(&mut drive);
    // The download of the other task is under way when the user edits the removed one.
    drive.meanwhile_down = Some(retitling(
        &phone,
        "휴대폰이 고침",
        "2026-12-05T10:30:00+09:00",
    ));
    phone.sync(&mut drive);
    settle(&mut mac, &mut phone, &mut drive);
    assert!(phone.titles().contains(&(1, "휴대폰이 고침".to_string())));
    assert!(mac.titles().contains(&(1, "휴대폰이 고침".to_string())));
}

#[test]
fn an_edit_made_while_a_new_file_goes_up_is_not_lost() {
    let (mut mac, mut phone, mut drive) = pair();
    let id = mac.add("새 할 일", "2026-12-05T10:00:00+09:00");
    let root = mac.store.root().to_path_buf();
    drive.meanwhile = Some(Box::new(move || {
        let edit = TaskEdit {
            status: Some(Status::Done),
            ..Default::default()
        };
        let store = Store::open(root).unwrap();
        store
            .edit(id, edit, at("2026-12-05T10:00:02+09:00"))
            .unwrap();
    }));
    mac.sync(&mut drive);
    settle(&mut mac, &mut phone, &mut drive);
    let tasks = phone.store.load().unwrap().tasks;
    let new = tasks.iter().find(|stored| stored.task.id == id).unwrap();
    assert_eq!(new.task.status, Status::Done);
}

#[test]
fn a_file_that_fails_does_not_stop_the_others_and_goes_up_next_time() {
    let (mut mac, mut phone, mut drive) = pair();
    mac.add("둘째", "2026-12-05T10:00:00+09:00");
    mac.add("셋째", "2026-12-05T10:01:00+09:00");
    drive.broken.insert("tasks/0002-둘째.md".into());
    let out = mac.sync(&mut drive);
    assert_eq!((out.uploaded, out.failed, out.to_upload), (1, 1, 1));
    assert_eq!(out.error.as_ref().map(SyncError::kind), Some("DriveError"));
    assert_eq!(
        mac.record.last_error.as_ref().map(|e| e.kind.as_str()),
        Some("DriveError")
    );
    assert!(mac.record.last_sync.is_some(), "the earlier success stays");

    drive.broken.clear();
    let out = mac.sync(&mut drive);
    assert_eq!((out.uploaded, out.failed, out.to_upload), (1, 0, 0));
    assert!(mac.record.last_error.is_none());
    settle(&mut mac, &mut phone, &mut drive);
}

#[test]
fn many_new_files_go_up_in_groups_and_one_failure_stops_none() {
    let (mut mac, mut phone, mut drive) = pair();
    for n in 0..70 {
        mac.add(&format!("묶음{n}"), "2026-12-05T10:00:00+09:00");
    }
    drive.broken.insert("tasks/0040-묶음38.md".into());
    drive.groups.clear();
    let mut seen = Vec::new();
    let out = sync_with(
        &mac.store,
        &mut drive,
        &mut mac.record,
        at("2026-12-07T12:00:00+09:00"),
        false,
        &mut |done, total| seen.push((done, total)),
    )
    .unwrap();
    assert_eq!((out.uploaded, out.failed, out.to_upload), (69, 1, 1));
    assert_eq!(drive.groups, [32, 32, 6]);
    assert_eq!(&seen[..3], [(32, 70), (64, 70), (70, 70)]);

    drive.broken.clear();
    settle(&mut mac, &mut phone, &mut drive);
    assert_eq!(phone.titles().len(), 71);
}

#[test]
fn a_download_that_fails_leaves_no_task_behind() {
    let (mut mac, mut phone, mut drive) = pair();
    mac.add("둘째", "2026-12-05T10:00:00+09:00");
    mac.sync(&mut drive);
    drive.broken.insert("tasks/0002-둘째.md".into());
    let out = phone.sync(&mut drive);
    assert_eq!((out.downloaded, out.failed), (0, 1));
    assert_eq!(phone.titles().len(), 1);
    assert!(!snapshot(&phone).keys().any(|path| path.contains("둘째")));
    assert!(phone.record.pending.contains("tasks/0002-둘째.md"));
    drive.broken.clear();
    settle(&mut mac, &mut phone, &mut drive);
}

#[test]
fn losing_the_record_loses_no_task() {
    let (mut mac, mut phone, mut drive) = pair();
    mac.add("둘째", "2026-12-05T10:00:00+09:00");
    phone.retitle(1, "기록 없이 고침", "2026-12-05T11:00:00+09:00");
    mac.sync(&mut drive);
    phone.record = Record::new(phone.store.root(), "root", "Tooktak");
    let out = phone.sync(&mut drive);
    // Without a record the differing file counts as changed on both sides (FR-051).
    assert_eq!(out.kept_both, 1);
    settle(&mut mac, &mut phone, &mut drive);
    assert_eq!(
        mac.titles(),
        [(1, "기록 없이 고침".to_string()), (2, "둘째".to_string())]
    );
    assert_eq!(mac.store.conflicts().unwrap()[0].task.title, "공통");
}

#[test]
fn nothing_changed_means_no_transfer_and_no_hashing() {
    let (mut mac, _phone, mut drive) = pair();
    let (uploads, downloads) = (drive.uploads, drive.downloads);
    let out = mac.sync(&mut drive);
    assert_eq!(out.hashed, 0);
    assert_eq!((drive.uploads, drive.downloads), (uploads, downloads));
}

#[test]
fn two_remote_files_with_one_name_become_one() {
    let (mut mac, mut phone, mut drive) = pair();
    let (path, bytes) = snapshot(&mac)
        .into_iter()
        .find(|(path, _)| path.starts_with("tasks/"))
        .unwrap();
    let other = String::from_utf8(bytes)
        .unwrap()
        .replace("title: 공통", "title: 같은 이름의 다른 파일");
    drive.put(&path, other.as_bytes());
    settle(&mut mac, &mut phone, &mut drive);
    assert_eq!(drive.at(&path).len(), 1);
    assert_eq!(mac.titles().len(), 1);
    assert_eq!(mac.store.conflicts().unwrap().len(), 1);
}

#[test]
fn attachments_travel_with_their_task() {
    let (mut mac, mut phone, mut drive) = pair();
    let source = mac.store.root().join("../shot.png");
    fs::write(&source, b"png").unwrap();
    let new = NewTask {
        title: "첨부".into(),
        attach: vec![source],
        ..Default::default()
    };
    let added = mac.store.add(new, at("2026-12-05T10:00:00+09:00")).unwrap();
    settle(&mut mac, &mut phone, &mut drive);
    let attached = &added.task.attachments[0];
    assert_eq!(fs::read(phone.store.root().join(attached)).unwrap(), b"png");

    phone
        .store
        .remove(added.task.id, at("2026-12-05T11:00:00+09:00"))
        .unwrap();
    settle(&mut mac, &mut phone, &mut drive);
    assert!(!mac.store.root().join(attached).exists());
    assert!(mac.store.root().join("trash").join(attached).exists());
}

#[test]
fn an_unreachable_remote_changes_nothing_and_is_noted() {
    let (mut mac, _phone, mut drive) = pair();
    mac.add("둘째", "2026-12-05T10:00:00+09:00");
    let before = snapshot(&mac);
    drive.offline = true;
    let error = sync(
        &mac.store,
        &mut drive,
        &mut mac.record,
        at("2026-12-07T12:00:00+09:00"),
        false,
    );
    assert_eq!(error.unwrap_err().kind(), "Offline");
    assert_eq!(snapshot(&mac), before);
    assert_eq!(mac.record.last_error.as_ref().unwrap().kind, "Offline");
}

#[test]
fn a_dry_run_counts_and_changes_nothing() {
    let (mut mac, _phone, mut drive) = pair();
    mac.add("둘째", "2026-12-05T10:00:00+09:00");
    let record = mac.record.clone();
    let out = sync(
        &mac.store,
        &mut drive,
        &mut mac.record,
        at("2026-12-07T12:00:00+09:00"),
        true,
    )
    .unwrap();
    assert_eq!(out.uploaded, 1);
    assert_eq!(drive.files.len(), 1);
    assert_eq!(mac.record, record);
}
