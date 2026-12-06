//! Integration tests for the `tooktak` binary. Scenario numbers refer to `spec.md`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

struct Env {
    _dir: tempfile::TempDir,
    store: PathBuf,
}

impl Env {
    fn new() -> Env {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("store");
        Env { _dir: dir, store }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tooktak"))
            .env("TOOKTAK_STORE", &self.store)
            // The per-device sync record stays inside the test folder.
            .env("TOOKTAK_STATE_DIR", self.store.with_file_name("state"))
            .env("TZ", "Asia/Seoul")
            .args(args)
            .output()
            .unwrap()
    }

    /// Runs with `--json` and returns the exit code and the parsed standard output.
    fn json(&self, args: &[&str]) -> (i32, Value) {
        let mut full = vec!["--json"];
        full.extend_from_slice(args);
        let output = self.run(&full);
        let text = String::from_utf8(output.stdout).unwrap();
        let value =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("not JSON ({e}): {text}"));
        (output.status.code().unwrap(), value)
    }

    fn ok(&self, args: &[&str]) -> Value {
        let (code, value) = self.json(args);
        assert_eq!(code, 0, "{value}");
        assert_eq!(value["ok"], true);
        value
    }

    fn task_files(&self) -> Vec<PathBuf> {
        let dir = self.store.join("tasks");
        if !dir.is_dir() {
            return Vec::new();
        }
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        files.sort();
        files
    }
}

fn ids(value: &Value) -> Vec<u64> {
    value["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| task["id"].as_u64().unwrap())
        .collect()
}

/// The path of a task's attachment file. The folder name ends with part of the task's
/// identifier, so tests look the folder up by its number.
fn att(env: &Env, id: u32, rest: &str) -> String {
    let prefix = format!("{id:04}");
    let folder = ["attachments", "trash/attachments"]
        .iter()
        .filter_map(|dir| std::fs::read_dir(env.store.join(dir)).ok())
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

fn text_of(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

// ---- Foundational ----

#[test]
fn missing_store_setting_is_an_input_error() {
    let output = Command::new(env!("CARGO_BIN_EXE_tooktak"))
        .env_remove("TOOKTAK_STORE")
        .args(["list"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("TOOKTAK_STORE"));
}

#[test]
fn commands_other_than_add_fail_when_the_store_folder_is_missing() {
    let env = Env::new();
    let (code, value) = env.json(&["list"]);
    assert_eq!(code, 1);
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["kind"], "StoreUnavailable");
    assert!(!env.store.exists());
}

// ---- User Story 1 ----

#[test]
fn us1_s1_add_with_title_only_uses_defaults() {
    let env = Env::new();
    let task = &env.ok(&["add", "관리비 납부"])["task"];
    assert_eq!(task["id"], 1);
    assert_eq!(task["order"], 1);
    assert_eq!(task["status"], "todo");
    assert_eq!(task["due"], Value::Null);
    assert_eq!(task["title"], "관리비 납부");
}

#[test]
fn us1_s2_add_with_fields_writes_one_file_with_all_values() {
    let env = Env::new();
    env.ok(&[
        "add",
        "치과 예약",
        "--detail",
        "오전 시간으로 요청",
        "--due",
        "2026-12-10",
    ]);
    let files = env.task_files();
    assert_eq!(files.len(), 1);
    let text = text_of(&files[0]);
    assert!(text.starts_with("---\ntooktak: 1\nid: 1\nuid: "));
    assert!(text.contains("\ntitle: 치과 예약\nstatus: todo\norder: 1\ndue: 2026-12-10\n"));
    assert!(text.ends_with("---\n오전 시간으로 요청\n"));
}

#[test]
fn us1_s3_numbers_increase_and_new_tasks_go_last() {
    let env = Env::new();
    env.ok(&["add", "a"]);
    env.ok(&["add", "b"]);
    let task = &env.ok(&["add", "c"])["task"];
    assert_eq!(task["id"], 3);
    assert_eq!(task["order"], 3);
}

#[test]
fn us1_s4_list_shows_every_task_with_summary_fields() {
    let env = Env::new();
    env.ok(&["add", "a"]);
    env.ok(&["add", "b", "--due", "2026-12-10"]);
    env.ok(&["add", "c"]);
    let listed = env.ok(&["list"]);
    assert_eq!(ids(&listed), [1, 2, 3]);
    let second = &listed["tasks"][1];
    for key in ["id", "title", "status", "order", "due"] {
        assert!(second.get(key).is_some(), "missing {key}");
    }
    assert_eq!(second["due"], "2026-12-10");
    assert!(second.get("detail").is_none());
    assert_eq!(listed["problems"], serde_json::json!([]));

    let human = String::from_utf8(env.run(&["list"]).stdout).unwrap();
    assert!(human.contains("할 일") && human.contains("2026-12-10") && human.contains('b'));
}

#[test]
fn us1_s5_default_list_hides_finished_tasks_and_sorts_by_order() {
    let env = Env::new();
    env.ok(&["add", "a"]);
    env.ok(&["add", "끝난 일", "--status", "완료"]);
    env.ok(&["add", "c", "--order", "1"]);
    assert_eq!(ids(&env.ok(&["list"])), [3, 1]);
    assert_eq!(ids(&env.ok(&["list", "--all"])), [3, 1, 2]);
}

#[test]
fn us1_s6_list_filters_by_status() {
    let env = Env::new();
    env.ok(&["add", "a"]);
    env.ok(&["add", "b", "--status", "done"]);
    env.ok(&["add", "c", "--status", "doing"]);
    assert_eq!(ids(&env.ok(&["list", "--status", "done"])), [2]);
    assert_eq!(
        ids(&env.ok(&["list", "--status", "todo", "--status", "doing"])),
        [1, 3]
    );
}

#[test]
fn us1_s7_show_returns_every_field() {
    let env = Env::new();
    env.ok(&["add", "a"]);
    env.ok(&[
        "add",
        "치과 예약",
        "--detail",
        "오전 시간으로 요청",
        "--due",
        "2026-12-10 18:00",
    ]);
    let task = &env.ok(&["show", "2"])["task"];
    assert_eq!(task["id"], 2);
    assert_eq!(task["detail"], "오전 시간으로 요청\n");
    assert_eq!(task["due"], "2026-12-10T18:00:00+09:00");
    assert_eq!(task["links"], serde_json::json!([]));
    assert_eq!(task["attachments"], serde_json::json!([]));
    assert_eq!(task["source_text"], Value::Null);
    assert_eq!(task["completed"], Value::Null);
    assert!(task["file"].as_str().unwrap().starts_with("tasks/0002-"));
    for key in ["created", "updated", "overdue"] {
        assert!(task.get(key).is_some(), "missing {key}");
    }
    let human = String::from_utf8(env.run(&["show", "2"]).stdout).unwrap();
    assert!(human.contains("치과 예약") && human.contains("오전 시간으로 요청"));
}

#[test]
fn us1_s8_empty_title_is_rejected_without_changes() {
    let env = Env::new();
    env.ok(&["add", "a"]);
    let (code, value) = env.json(&["add", "   "]);
    assert_eq!(code, 2);
    assert_eq!(value["error"]["kind"], "EmptyTitle");
    assert_eq!(env.task_files().len(), 1);

    let human = env.run(&["add", ""]);
    assert_eq!(human.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&human.stderr).contains("제목"));
}

// ---- Edge cases reachable in User Story 1 ----

#[test]
fn invalid_values_are_input_errors() {
    let env = Env::new();
    let long = "가".repeat(201);
    for (args, kind) in [
        (vec!["add", long.as_str()], "TitleTooLong"),
        (vec!["add", "x", "--status", "later"], "InvalidStatus"),
        (vec!["add", "x", "--order", "0"], "InvalidOrder"),
        (vec!["add", "x", "--due", "someday"], "InvalidDue"),
        (
            vec!["add", "x", "--status", "done", "--order", "1"],
            "OrderOnFinished",
        ),
    ] {
        let (code, value) = env.json(&args);
        assert_eq!(code, 2, "{args:?}");
        assert_eq!(value["error"]["kind"], kind);
    }
    assert!(env.task_files().is_empty());
}

#[test]
fn unknown_number_is_a_runtime_error() {
    let env = Env::new();
    env.ok(&["add", "a"]);
    let (code, value) = env.json(&["show", "7"]);
    assert_eq!(code, 1);
    assert_eq!(value["error"]["kind"], "TaskNotFound");
}

#[test]
fn overdue_tasks_are_marked() {
    let env = Env::new();
    env.ok(&["add", "지난 일", "--due", "2020-01-01"]);
    let listed = env.ok(&["list", "--due", "overdue"]);
    assert_eq!(ids(&listed), [1]);
    assert_eq!(listed["tasks"][0]["overdue"], true);
    let human = String::from_utf8(env.run(&["list"]).stdout).unwrap();
    assert!(human.contains("기한 지남"));
}

#[test]
fn broken_files_are_reported_and_left_alone() {
    let env = Env::new();
    env.ok(&["add", "a"]);
    let broken = env.store.join("tasks/broken.md");
    std::fs::write(&broken, "not a task").unwrap();
    let listed = env.ok(&["list"]);
    assert_eq!(ids(&listed), [1]);
    assert_eq!(listed["problems"][0]["kind"], "unreadable");
    assert_eq!(listed["problems"][0]["file"], "tasks/broken.md");
    assert_eq!(text_of(&broken), "not a task");
    let human = env.run(&["list"]);
    assert_eq!(human.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&human.stderr).contains("broken.md"));
}

// ---- User Story 2 ----

fn orders(env: &Env) -> Vec<(u64, Value)> {
    let listed = env.ok(&["list", "--all"]);
    let mut pairs: Vec<(u64, Value)> = listed["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| (task["id"].as_u64().unwrap(), task["order"].clone()))
        .collect();
    pairs.sort_by_key(|pair| pair.0);
    pairs
}

#[test]
fn us2_s1_edit_changes_only_the_given_fields() {
    let env = Env::new();
    let before = env.ok(&["add", "관리비 납부"])["task"].clone();
    let after =
        env.ok(&["edit", "1", "--title", "관리비 이체", "--due", "2026-12-10"])["task"].clone();
    assert_eq!(after["title"], "관리비 이체");
    assert_eq!(after["due"], "2026-12-10");
    for key in ["id", "order", "status", "created", "file", "detail"] {
        assert_eq!(after[key], before[key], "{key}");
    }
}

#[test]
fn us2_s2_moving_to_the_front_shifts_the_others() {
    let env = Env::new();
    for title in ["A", "B", "C"] {
        env.ok(&["add", title]);
    }
    env.ok(&["edit", "3", "--order", "1"]);
    assert_eq!(orders(&env), [(1, 2.into()), (2, 3.into()), (3, 1.into())]);
    assert_eq!(ids(&env.ok(&["list"])), [3, 1, 2]);
}

#[test]
fn us2_s3_s4_completing_and_reopening() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    env.ok(&["add", "B"]);
    let done = env.ok(&["edit", "1", "--status", "done"])["task"].clone();
    assert!(done["completed"].is_string());
    assert_eq!(done["order"], Value::Null);
    assert_eq!(ids(&env.ok(&["list"])), [2]);

    let reopened = env.ok(&["edit", "1", "--status", "할 일"])["task"].clone();
    assert_eq!(reopened["completed"], Value::Null);
    assert_eq!(reopened["order"], 3);
    assert_eq!(ids(&env.ok(&["list"])), [2, 1]);
}

#[test]
fn us2_s5_invalid_values_are_rejected_without_changes() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    let file = env.task_files().remove(0);
    let before = text_of(&file);
    for (args, kind, code) in [
        (vec!["edit", "1", "--status", "later"], "InvalidStatus", 2),
        (vec!["edit", "1", "--order", "0"], "InvalidOrder", 2),
        (vec!["edit", "1", "--due", "someday"], "InvalidDue", 2),
        (
            vec!["edit", "1", "--status", "done", "--order", "1"],
            "OrderOnFinished",
            2,
        ),
        (vec!["edit", "1"], "NothingToEdit", 2),
        (vec!["edit", "9", "--title", "x"], "TaskNotFound", 1),
    ] {
        let (exit, value) = env.json(&args);
        assert_eq!(exit, code, "{args:?}");
        assert_eq!(value["error"]["kind"], kind);
    }
    assert_eq!(text_of(&file), before);
    let human = env.run(&["edit", "1", "--status", "later"]);
    assert!(String::from_utf8_lossy(&human.stderr).contains("todo"));
}

#[test]
fn us2_s6_clearing_the_due_date() {
    let env = Env::new();
    env.ok(&["add", "A", "--due", "2026-12-10"]);
    assert_eq!(
        env.ok(&["edit", "1", "--no-due"])["task"]["due"],
        Value::Null
    );
}

// ---- User Story 3 ----

fn outside_file(env: &Env, name: &str, content: &[u8]) -> String {
    let path = env.store.parent().unwrap().join(name);
    std::fs::write(&path, content).unwrap();
    path.to_str().unwrap().to_string()
}

#[test]
fn us3_s1_s2_s3_sources_are_kept_with_the_task() {
    let env = Env::new();
    let capture = outside_file(&env, "capture.png", b"img");
    let source = "[Web발신]  반품 접수 완료 \n  둘째 줄";
    env.ok(&[
        "add",
        "택배 반품",
        "--link",
        "https://example.com/return",
        "--attach",
        &capture,
        "--source-text",
        source,
    ]);
    std::fs::remove_file(&capture).unwrap();
    let task = env.ok(&["show", "1"])["task"].clone();
    assert_eq!(
        task["links"],
        serde_json::json!(["https://example.com/return"])
    );
    assert_eq!(
        task["attachments"],
        serde_json::json!([{ "path": att(&env, 1, "capture.png"), "exists": true, "pending": false }])
    );
    assert_eq!(task["source_text"], source);
    assert_eq!(
        std::fs::read(env.store.join(att(&env, 1, "capture.png"))).unwrap(),
        b"img"
    );
    let human = String::from_utf8(env.run(&["show", "1"]).stdout).unwrap();
    assert!(human.contains("https://example.com/return") && human.contains("둘째 줄"));
}

#[test]
fn us3_s3_source_text_from_a_file_is_kept_byte_for_byte() {
    let env = Env::new();
    let content = "첫 줄\r\n\t탭과 줄 끝 공백  \n\n";
    let file = outside_file(&env, "message.txt", content.as_bytes());
    env.ok(&["add", "문자", "--source-file", &file]);
    assert_eq!(
        std::fs::read(env.store.join(att(&env, 1, "source.txt"))).unwrap(),
        content.as_bytes()
    );
    assert_eq!(env.ok(&["show", "1"])["task"]["source_text"], content);
}

#[test]
fn us3_s4_sources_can_be_added_and_removed_later() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    let capture = outside_file(&env, "capture.png", b"img");
    let with = env.ok(&[
        "edit",
        "1",
        "--link",
        "https://example.com/a",
        "--attach",
        &capture,
        "--source-text",
        "원문",
    ])["task"]
        .clone();
    assert_eq!(with["attachments"][0]["path"], att(&env, 1, "capture.png"));
    let without = env.ok(&[
        "edit",
        "1",
        "--remove-link",
        "https://example.com/a",
        "--detach",
        "capture.png",
        "--no-source-text",
    ])["task"]
        .clone();
    assert_eq!(without["links"], serde_json::json!([]));
    assert_eq!(without["attachments"], serde_json::json!([]));
    assert_eq!(without["source_text"], Value::Null);
    assert!(!env.store.join(att(&env, 1, "capture.png")).exists());
}

#[test]
fn us3_s5_missing_attachment_file_is_rejected() {
    let env = Env::new();
    let (code, value) = env.json(&["add", "A", "--attach", "/no/such/file.png"]);
    assert_eq!(code, 2);
    assert_eq!(value["error"]["kind"], "AttachmentNotFound");
    assert!(env.task_files().is_empty());
    let (code, value) = env.json(&["add", "A", "--link", "example.com"]);
    assert_eq!(
        (code, value["error"]["kind"].as_str()),
        (2, Some("InvalidLink"))
    );
}

#[test]
fn deleted_attachment_is_marked_missing() {
    let env = Env::new();
    let capture = outside_file(&env, "capture.png", b"img");
    env.ok(&["add", "A", "--attach", &capture]);
    std::fs::remove_file(env.store.join(att(&env, 1, "capture.png"))).unwrap();
    let shown = env.ok(&["show", "1"]);
    assert_eq!(shown["task"]["attachments"][0]["exists"], false);
    assert_eq!(shown["problems"][0]["kind"], "missing_attachment");
    let human = String::from_utf8(env.run(&["show", "1"]).stdout).unwrap();
    assert!(human.contains("(파일 없음)"));
}

// ---- User Story 4 ----

#[test]
fn us4_s1_s2_hand_edited_and_hand_made_files() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    let file = env.task_files().remove(0);
    std::fs::write(
        &file,
        text_of(&file).replace("title: A", "title: 직접 고친 제목\ndue: 2026-12-24"),
    )
    .unwrap();
    std::fs::write(
        env.store.join("tasks/mine.md"),
        "---\nid: 5\ntitle: 직접 만든 할 일\ncreated: 2026-12-01T10:00:00+09:00\nupdated: 2026-12-01T10:00:00+09:00\n---\n",
    )
    .unwrap();
    let task = env.ok(&["show", "1"])["task"].clone();
    assert_eq!(
        (task["title"].as_str(), task["due"].as_str()),
        (Some("직접 고친 제목"), Some("2026-12-24"))
    );
    assert_eq!(ids(&env.ok(&["list"])), [1, 5]);
}

#[test]
fn us4_s3_broken_file_among_ten_good_ones() {
    let env = Env::new();
    for n in 1..=10 {
        env.ok(&["add", &format!("할 일 {n}")]);
    }
    let broken = env.store.join("tasks/broken.md");
    std::fs::write(&broken, "---\ntitle: 닫히지 않음\n").unwrap();
    let listed = env.ok(&["list"]);
    assert_eq!(ids(&listed).len(), 10);
    assert_eq!(listed["problems"].as_array().unwrap().len(), 1);
    assert_eq!(listed["problems"][0]["file"], "tasks/broken.md");
    assert!(listed["problems"][0]["message"].is_string());
    assert_eq!(text_of(&broken), "---\ntitle: 닫히지 않음\n");
}

#[test]
fn us4_s4_unknown_keys_survive_an_edit() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    let file = env.task_files().remove(0);
    std::fs::write(
        &file,
        text_of(&file).replacen("\n---\n", "\nmemo: 직접 추가\n---\n", 1),
    )
    .unwrap();
    env.ok(&["edit", "1", "--due", "2026-12-12"]);
    let text = text_of(&file);
    assert!(
        text.contains("due: 2026-12-12\n") && text.contains("\nmemo: 직접 추가\n---\n"),
        "{text}"
    );
}

#[test]
fn us4_s5_title_only_file_gets_a_number() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    let file = env.store.join("tasks/note.md");
    std::fs::write(&file, "---\ntitle: 제목만\n---\n").unwrap();
    let listed = env.ok(&["list"]);
    assert_eq!(ids(&listed), [1, 2]);
    assert_eq!(listed["tasks"][1]["status"], "todo");
    assert_eq!(listed["tasks"][1]["order"], 2);
    assert!(text_of(&file).contains("\nid: 2\n"));
}

#[test]
fn an_exact_copy_of_a_task_file_is_dropped() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    let file = env.task_files().remove(0);
    std::fs::copy(&file, env.store.join("tasks/copy.md")).unwrap();
    let listed = env.ok(&["list"]);
    assert_eq!(ids(&listed), [1]);
    assert_eq!(listed["problems"], serde_json::json!([]));
    assert_eq!(listed["reconciled"], serde_json::json!([]));
    assert_eq!(env.task_files(), [file]);
    env.ok(&["edit", "1", "--title", "x"]);
}

// ---- User Story 5 ----

#[test]
fn us5_s1_s2_remove_and_restore() {
    let env = Env::new();
    let capture = outside_file(&env, "receipt.jpg", b"img");
    env.ok(&["add", "A"]);
    env.ok(&["add", "정산", "--attach", &capture, "--source-text", "원문"]);
    let before = env.ok(&["show", "2"])["task"].clone();

    let removed = env.ok(&["rm", "2"]);
    assert_eq!(
        (
            removed["task"]["id"].as_u64(),
            removed["task"]["title"].as_str()
        ),
        (Some(2), Some("정산"))
    );
    assert_eq!(ids(&env.ok(&["list", "--all"])), [1]);
    assert_eq!(ids(&env.ok(&["trash"])), [2]);
    assert_eq!(env.json(&["show", "2"]).0, 1);

    let restored = env.ok(&["restore", "2"])["task"].clone();
    assert_eq!(restored, before);
    assert_eq!(env.ok(&["show", "2"])["task"], before);
    assert_eq!(ids(&env.ok(&["trash"])), Vec::<u64>::new());
}

#[test]
fn list_search_selects_tasks_by_part_of_the_title() {
    let env = Env::new();
    env.ok(&["add", "관리비 납부"]);
    env.ok(&["add", "Review PR"]);
    env.ok(&["add", "12월 관리비 정산", "--status", "done"]);

    assert_eq!(ids(&env.ok(&["list", "--search", "관리비"])), [1]);
    assert_eq!(
        ids(&env.ok(&["list", "--all", "--search", "관리비"])),
        [1, 3]
    );
    assert_eq!(ids(&env.ok(&["list", "--search", "review"])), [2]);
    assert_eq!(
        ids(&env.ok(&["list", "--search", "없는 말"])),
        Vec::<u64>::new()
    );
    assert_eq!(ids(&env.ok(&["list", "--search", ""])), [1, 2]);
}

#[test]
fn trash_search_selects_removed_tasks_by_part_of_the_title() {
    let env = Env::new();
    env.ok(&["add", "관리비 납부"]);
    env.ok(&["add", "치과 예약"]);
    env.ok(&["add", "Dentist call"]);
    env.ok(&["rm", "1"]);
    env.ok(&["rm", "2"]);
    env.ok(&["rm", "3"]);

    assert_eq!(ids(&env.ok(&["trash", "--search", "치과"])), [2]);
    assert_eq!(ids(&env.ok(&["trash", "--search", "DENTIST"])), [3]);
    assert_eq!(ids(&env.ok(&["trash", "--search", ""])).len(), 3);
    assert_eq!(ids(&env.ok(&["trash"])).len(), 3);
}

#[test]
fn us5_s3_purge_needs_confirmation_and_cannot_be_undone() {
    let env = Env::new();
    let capture = outside_file(&env, "receipt.jpg", b"img");
    env.ok(&["add", "정산", "--attach", &capture]);
    env.ok(&["rm", "1"]);

    // Tests do not run in a terminal, so a purge without --yes must be refused.
    let (code, value) = env.json(&["purge", "1"]);
    assert_eq!(
        (code, value["error"]["kind"].as_str()),
        (2, Some("ConfirmationRequired"))
    );
    assert_eq!(ids(&env.ok(&["trash"])), [1]);

    let purged = env.ok(&["purge", "1", "--yes"]);
    assert_eq!(purged["task"]["title"], "정산");
    assert_eq!(ids(&env.ok(&["trash"])), Vec::<u64>::new());
    assert!(
        !env.store
            .join(format!("trash/{}", att(&env, 1, "")))
            .exists()
    );
    let (code, value) = env.json(&["restore", "1"]);
    assert_eq!(
        (code, value["error"]["kind"].as_str()),
        (1, Some("TaskNotFound"))
    );
    let (code, _) = env.json(&["purge", "1", "--yes"]);
    assert_eq!(code, 1);
}

#[test]
fn removed_numbers_are_not_reused() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    env.ok(&["rm", "1"]);
    assert_eq!(env.ok(&["add", "B"])["task"]["id"], 2);
}

// ---- Edge cases (spec.md "Edge Cases") ----

#[test]
fn edge_same_title_twice_and_titles_with_special_characters() {
    let env = Env::new();
    env.ok(&["add", "장보기"]);
    env.ok(&["add", "장보기"]);
    let special = "회의: A/B 안 검토? 🎉 <최종>";
    env.ok(&["add", special]);
    assert_eq!(ids(&env.ok(&["list"])), [1, 2, 3]);
    assert_eq!(env.task_files().len(), 3);
    assert_eq!(env.ok(&["show", "3"])["task"]["title"], special);
}

#[test]
fn edge_title_longer_than_200_characters_is_rejected() {
    let env = Env::new();
    let (code, value) = env.json(&["add", &"가".repeat(201)]);
    assert_eq!(
        (code, value["error"]["kind"].as_str()),
        (2, Some("TitleTooLong"))
    );
    assert!(value["error"]["message"].as_str().unwrap().contains("200"));
    assert_eq!(env.ok(&["add", &"가".repeat(200)])["task"]["id"], 1);
}

#[test]
fn edge_date_only_due_ends_at_the_end_of_that_day() {
    let env = Env::new();
    assert_eq!(
        env.ok(&["add", "오늘까지", "--due", "today"])["task"]["overdue"],
        false
    );
    assert_eq!(
        env.ok(&["add", "지남", "--due", "2020-01-01"])["task"]["overdue"],
        true
    );
    assert_eq!(ids(&env.ok(&["list", "--due", "overdue"])), [2]);
    assert_eq!(ids(&env.ok(&["list", "--due", "today"])), [1, 2]);
}

#[test]
fn edge_order_beyond_the_largest_is_kept_as_given() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    assert_eq!(env.ok(&["add", "B", "--order", "50"])["task"]["order"], 50);
    assert_eq!(env.ok(&["add", "C"])["task"]["order"], 51);
    assert_eq!(env.ok(&["edit", "1", "--order", "99"])["task"]["order"], 99);
    assert_eq!(ids(&env.ok(&["list"])), [2, 3, 1]);
}

#[test]
fn edge_same_order_by_hand_and_after_restore() {
    let env = Env::new();
    for title in ["A", "B", "C"] {
        env.ok(&["add", title]);
    }
    let file = env.task_files().remove(2);
    std::fs::write(&file, text_of(&file).replace("order: 3", "order: 1")).unwrap();
    assert_eq!(ids(&env.ok(&["list"])), [1, 3, 2]);

    env.ok(&["rm", "2"]);
    env.ok(&["edit", "3", "--order", "2"]);
    assert_eq!(env.ok(&["restore", "2"])["task"]["order"], 2);
    let listed = env.ok(&["list"]);
    assert_eq!(ids(&listed), [1, 2, 3]);
    assert_eq!(listed["problems"], serde_json::json!([]));
}

#[test]
fn edge_finished_task_with_leftover_order_is_not_rewritten() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    let file = env.store.join("tasks/done.md");
    let text = "---\ntooktak: 1\nid: 7\ntitle: 직접 완료\nstatus: done\norder: 4\n\
                created: 2026-12-01T10:00:00+09:00\nupdated: 2026-12-01T10:00:00+09:00\n---\n";
    std::fs::write(&file, text).unwrap();
    assert_eq!(ids(&env.ok(&["list"])), [1]);
    assert_eq!(ids(&env.ok(&["list", "--status", "done"])), [7]);
    assert_eq!(env.ok(&["show", "7"])["task"]["completed"], Value::Null);
    // Only the identifier is added.
    let uid = env.ok(&["show", "7"])["task"]["uid"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        text_of(&file),
        text.replace("id: 7\n", &format!("id: 7\nuid: {uid}\n"))
    );
}

#[cfg(unix)]
#[test]
fn edge_read_only_store_fails_without_damage() {
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new();
    env.ok(&["add", "A"]);
    let file = env.task_files().remove(0);
    let before = text_of(&file);
    let tasks = env.store.join("tasks");
    std::fs::set_permissions(&tasks, std::fs::Permissions::from_mode(0o555)).unwrap();
    let edited = env.json(&["edit", "1", "--title", "B"]);
    let added = env.json(&["add", "C"]);
    std::fs::set_permissions(&tasks, std::fs::Permissions::from_mode(0o755)).unwrap();

    for (code, value) in [edited, added] {
        assert_eq!(code, 1, "{value}");
        assert!(!value["error"]["message"].as_str().unwrap().is_empty());
    }
    assert_eq!(text_of(&file), before);
    assert_eq!(env.task_files().len(), 1);
}

#[test]
fn edge_two_attachments_with_the_same_name_are_both_kept() {
    let env = Env::new();
    let first = outside_file(&env, "a.png", b"one");
    std::fs::create_dir(env.store.parent().unwrap().join("other")).unwrap();
    let second = outside_file(&env, "other/a.png", b"two");
    let task = env.ok(&["add", "A", "--attach", &first, "--attach", &second])["task"].clone();
    assert_eq!(task["attachments"][0]["path"], att(&env, 1, "a.png"));
    assert_eq!(task["attachments"][1]["path"], att(&env, 1, "a-2.png"));
    assert_eq!(
        std::fs::read(env.store.join(att(&env, 1, "a.png"))).unwrap(),
        b"one"
    );
    assert_eq!(
        std::fs::read(env.store.join(att(&env, 1, "a-2.png"))).unwrap(),
        b"two"
    );
}

#[test]
fn edge_newer_format_file_is_read_and_unknown_items_are_kept() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    let file = env.store.join("tasks/future.md");
    std::fs::write(
        &file,
        "---\ntooktak: 2\nid: 20\ntitle: 미래 포맷\norder: 9\npriority: high\n\
         created: 2026-12-01T10:00:00+09:00\nupdated: 2026-12-01T10:00:00+09:00\n---\n",
    )
    .unwrap();
    let listed = env.ok(&["list"]);
    assert_eq!(ids(&listed), [1, 20]);
    assert_eq!(listed["problems"][0]["kind"], "newer_format");
    env.ok(&["edit", "20", "--status", "doing"]);
    let text = text_of(&file);
    assert!(
        text.starts_with("---\ntooktak: 2\n") && text.contains("\npriority: high\n"),
        "{text}"
    );
}

// ---- Feature 004: reconciliation and the conflict archive ----

/// Two stores that started as copies of each other, like a Mac and a phone.
struct Devices {
    mac: Env,
    phone: Env,
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else if !target.exists() {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

impl Devices {
    fn new() -> Devices {
        let mac = Env::new();
        mac.ok(&["add", "기준 할 일"]);
        let phone = Env::new();
        copy_dir(&mac.store, &phone.store);
        Devices { mac, phone }
    }

    /// Gives the Mac the task files the phone has and the Mac lacks.
    fn deliver_tasks(&self) {
        copy_dir(
            &self.phone.store.join("tasks"),
            &self.mac.store.join("tasks"),
        );
    }
}

fn wait_a_second() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}

#[test]
fn f004_us1_tasks_registered_apart_get_distinct_numbers() {
    let devices = Devices::new();
    devices.mac.ok(&["add", "Mac에서 등록"]);
    wait_a_second();
    devices.phone.ok(&["add", "휴대폰에서 등록"]);
    devices.deliver_tasks();

    let listed = devices.mac.ok(&["list"]);
    assert_eq!(ids(&listed), [1, 2, 3]);
    assert_eq!(listed["tasks"][2]["title"], "휴대폰에서 등록");
    assert_eq!(listed["tasks"][2]["prev_ids"], serde_json::json!([2]));
    assert_eq!(listed["problems"], serde_json::json!([]));
    let event = &listed["reconciled"][0];
    assert_eq!(
        (
            event["kind"].as_str(),
            event["prev_id"].as_u64(),
            event["id"].as_u64()
        ),
        (Some("renumbered"), Some(2), Some(3))
    );
    assert_eq!(event["title"], "휴대폰에서 등록");
    // Reported once.
    assert_eq!(
        devices.mac.ok(&["list"])["reconciled"],
        serde_json::json!([])
    );

    // Number 2 still exists, so commands act on it and mention the other task.
    let shown = devices.mac.ok(&["show", "2"]);
    assert_eq!(shown["task"]["title"], "Mac에서 등록");
    assert_eq!(
        shown["also"],
        serde_json::json!([{ "id": 3, "title": "휴대폰에서 등록" }])
    );
    assert!(devices.mac.ok(&["show", "3"]).get("also").is_none());
}

#[test]
fn f004_us1_reconciliation_is_told_to_people_on_standard_error() {
    let devices = Devices::new();
    devices.mac.ok(&["add", "Mac에서 등록"]);
    wait_a_second();
    devices.phone.ok(&["add", "휴대폰에서 등록"]);
    devices.deliver_tasks();
    let output = devices.mac.run(&["list"]);
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(
        errors.contains("번호가 겹쳐서 \"휴대폰에서 등록\"의 번호를 2에서 3(으)로 바꿈"),
        "{errors}"
    );
}

#[test]
fn f004_us1_an_old_number_that_nobody_has_names_the_new_one() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    let file = env.task_files().remove(0);
    std::fs::write(
        &file,
        text_of(&file).replacen("\n---\n", "\nprev_ids:\n- 9\n---\n", 1),
    )
    .unwrap();
    for args in [
        vec!["show", "9"],
        vec!["edit", "9", "--title", "x"],
        vec!["rm", "9"],
    ] {
        let (code, value) = env.json(&args);
        assert_eq!(code, 1);
        assert_eq!(value["error"]["kind"], "TaskRenumbered");
        assert_eq!(value["error"]["message"], "9번은 1번 \"A\"(으)로 바뀜");
    }
    assert_eq!(env.ok(&["show", "1"])["task"]["title"], "A");
}

/// Task 1 edited on both devices; the phone's copy arrives beside the Mac's.
fn diverged() -> Devices {
    let devices = Devices::new();
    devices
        .mac
        .ok(&["edit", "1", "--title", "Mac에서 고친 제목"]);
    wait_a_second();
    devices.phone.ok(&["edit", "1", "--due", "2026-12-20"]);
    let name = devices.phone.task_files().remove(0);
    let name = name
        .file_name()
        .unwrap()
        .to_string_lossy()
        .replace(".md", ".sync-00000000.md");
    std::fs::copy(
        devices.phone.task_files().remove(0),
        devices.mac.store.join("tasks").join(name),
    )
    .unwrap();
    devices
}

#[test]
fn f004_us2_copies_edited_apart_become_one_and_the_other_is_archived() {
    let devices = diverged();
    let shown = devices.mac.ok(&["show", "1"]);
    assert_eq!(shown["task"]["title"], "기준 할 일");
    assert_eq!(shown["task"]["due"], "2026-12-20");
    assert_eq!(shown["reconciled"][0]["kind"], "merged");
    assert_eq!(
        shown["reconciled"][0]["conflicts"],
        serde_json::json!(["1.1"])
    );
    assert_eq!(devices.mac.task_files().len(), 1);

    let listed = devices.mac.ok(&["conflicts"]);
    let entry = &listed["conflicts"][0];
    assert_eq!(
        (entry["name"].as_str(), entry["id"].as_u64()),
        (Some("1.1"), Some(1))
    );
    assert!(entry["file"].as_str().unwrap().starts_with("conflicts/"));

    let detail = devices.mac.ok(&["conflicts", "show", "1.1"]);
    assert_eq!(detail["conflict"]["title"], "Mac에서 고친 제목");
    assert_eq!(detail["current"]["title"], "기준 할 일");
    assert_eq!(detail["differs"], serde_json::json!(["title", "due"]));

    let (code, missing) = devices.mac.json(&["conflicts", "show", "7.7"]);
    assert_eq!(
        (code, missing["error"]["kind"].as_str()),
        (1, Some("ConflictNotFound"))
    );
}

#[test]
fn f004_us2_restore_swaps_and_remove_needs_confirmation() {
    let devices = diverged();
    let mac = &devices.mac;
    mac.ok(&["list"]);
    let restored = mac.ok(&["conflicts", "restore", "1.1"]);
    assert_eq!(restored["task"]["title"], "Mac에서 고친 제목");
    assert_eq!(restored["task"]["due"], Value::Null);
    assert_eq!(restored["archived"], "1.1");
    assert_eq!(mac.ok(&["show", "1"])["task"]["title"], "Mac에서 고친 제목");
    assert_eq!(
        mac.ok(&["conflicts", "show", "1.1"])["conflict"]["due"],
        "2026-12-20"
    );

    let (code, refused) = mac.json(&["conflicts", "remove", "1.1"]);
    assert_eq!(
        (code, refused["error"]["kind"].as_str()),
        (2, Some("ConfirmationRequired"))
    );
    assert_eq!(
        mac.ok(&["conflicts"])["conflicts"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        mac.ok(&["conflicts", "remove", "1.1", "--yes"])["removed"],
        serde_json::json!(["1.1"])
    );
    assert_eq!(mac.ok(&["conflicts"])["conflicts"], serde_json::json!([]));
    assert_eq!(
        mac.ok(&["conflicts", "remove", "--all", "--yes"])["removed"],
        serde_json::json!([])
    );
    assert_eq!(mac.ok(&["show", "1"])["task"]["title"], "Mac에서 고친 제목");
}

#[test]
fn f004_us3_an_edit_after_a_removal_keeps_the_task_listed() {
    let devices = Devices::new();
    devices.mac.ok(&["rm", "1"]);
    wait_a_second();
    devices
        .phone
        .ok(&["edit", "1", "--detail", "삭제한 뒤에 고침"]);
    devices.deliver_tasks();
    let listed = devices.mac.ok(&["list"]);
    assert_eq!(ids(&listed), [1]);
    assert_eq!(listed["reconciled"][0]["kind"], "kept_after_trash");
    assert_eq!(
        devices.mac.ok(&["show", "1"])["task"]["detail"],
        "삭제한 뒤에 고침\n"
    );
    assert_eq!(devices.mac.ok(&["trash"])["tasks"], serde_json::json!([]));
}

#[test]
fn f004_remove_records_the_time_and_restore_drops_it() {
    let env = Env::new();
    env.ok(&["add", "A"]);
    let before = text_of(&env.task_files()[0]);
    let removed = env.ok(&["rm", "1"]);
    let trashed = text_of(&env.store.join(removed["task"]["file"].as_str().unwrap()));
    assert!(trashed.contains("\ntrashed: "));
    env.ok(&["restore", "1"]);
    assert_eq!(text_of(&env.task_files()[0]), before);
}

/// A folder on this machine that stands in for Google Drive.
fn remote(env: &Env) -> String {
    env.store
        .with_file_name("remote")
        .to_string_lossy()
        .into_owned()
}

fn connect(env: &Env, remote: &str) -> Value {
    env.ok(&["sync", "connect", "--local-dir", remote])
}

#[test]
fn f004_us5_sync_needs_a_connection() {
    let env = Env::new();
    env.ok(&["add", "하나"]);
    for args in [&["sync"][..], &["sync", "--dry-run"]] {
        let (code, value) = env.json(args);
        assert_eq!(code, 1);
        assert_eq!(value["error"]["kind"], "NotConnected");
    }
    let listed = env.ok(&["list"]);
    assert_eq!(
        listed["sync"],
        serde_json::json!({ "connected": false, "conflicts": 0 })
    );
    assert_eq!(env.ok(&["sync", "status"])["sync"]["connected"], false);
}

#[test]
fn f004_us5_two_stores_agree_through_one_remote_folder() {
    let (mac, phone) = (Env::new(), Env::new());
    let shared = remote(&mac);
    mac.ok(&["add", "Mac에서 등록"]);
    let connected = connect(&mac, &shared);
    assert_eq!(connected["sync"]["uploaded"], 1);

    phone.ok(&["add", "휴대폰에서 등록"]);
    let joined = connect(&phone, &shared);
    assert_eq!(joined["sync"]["downloaded"], 1);
    assert_eq!(joined["reconciled"][0]["kind"], "renumbered");

    let synced = mac.ok(&["sync"]);
    assert_eq!(synced["sync"]["failed"], 0);
    assert!(synced["sync"]["duration_ms"].is_u64());
    let titles = |env: &Env| -> Vec<(u64, String)> {
        env.ok(&["list"])["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|task| {
                (
                    task["id"].as_u64().unwrap(),
                    task["title"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    assert_eq!(titles(&mac), titles(&phone));
    assert_eq!(titles(&mac).len(), 2);

    let quiet = mac.ok(&["sync"]);
    assert_eq!(
        (&quiet["sync"]["uploaded"], &quiet["sync"]["downloaded"]),
        (&serde_json::json!(0), &serde_json::json!(0))
    );
}

#[test]
fn f004_us5_a_dry_run_counts_and_changes_nothing() {
    let env = Env::new();
    env.ok(&["add", "하나"]);
    let shared = remote(&env);
    connect(&env, &shared);
    env.ok(&["add", "둘"]);
    let planned = env.ok(&["sync", "--dry-run"]);
    assert_eq!(planned["sync"]["uploaded"], 1);
    assert_eq!(planned["sync"]["dry_run"], true);
    assert_eq!(
        std::fs::read_dir(Path::new(&shared).join("tasks"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(env.ok(&["sync", "status"])["sync"]["to_upload"], 1);
}

#[test]
fn f004_us5_connecting_inside_the_drive_app_folder_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir
        .path()
        .join("Library/CloudStorage/GoogleDrive-me@example.com/My Drive/store");
    let env = Env { _dir: dir, store };
    env.ok(&["add", "하나"]);
    let shared = remote(&env);
    let (code, value) = env.json(&["sync", "connect", "--local-dir", &shared]);
    assert_eq!(code, 2);
    assert_eq!(value["error"]["kind"], "ConfirmationRequired");
    assert_eq!(env.ok(&["sync", "status"])["sync"]["connected"], false);
    let connected = env.ok(&["sync", "connect", "--local-dir", &shared, "--yes"]);
    assert_eq!(connected["sync"]["uploaded"], 1);
}

#[test]
fn f004_us5_disconnect_keeps_the_files() {
    let env = Env::new();
    env.ok(&["add", "하나"]);
    let shared = remote(&env);
    connect(&env, &shared);
    assert_eq!(env.ok(&["sync", "disconnect"])["disconnected"], true);
    assert_eq!(env.ok(&["sync", "status"])["sync"]["connected"], false);
    assert_eq!(env.task_files().len(), 1);
    assert_eq!(
        std::fs::read_dir(Path::new(&shared).join("tasks"))
            .unwrap()
            .count(),
        1
    );
    assert_eq!(env.json(&["sync"]).1["error"]["kind"], "NotConnected");
}

#[test]
fn f004_us4_the_status_is_shown_without_the_network() {
    let env = Env::new();
    env.ok(&["add", "하나"]);
    let shared = remote(&env);
    connect(&env, &shared);
    let status = env.ok(&["sync", "status"])["sync"].clone();
    assert_eq!(status["connected"], true);
    assert!(status["last_sync"].is_string());
    assert_eq!(status["last_error"], Value::Null);
    assert_eq!(
        (
            &status["to_upload"],
            &status["pending_attachments"],
            &status["conflicts"]
        ),
        (
            &serde_json::json!(0),
            &serde_json::json!(0),
            &serde_json::json!(0)
        )
    );
    assert_eq!(env.ok(&["list"])["sync"], status);

    // The remote folder is gone: the next run fails and the status says why.
    std::fs::remove_dir_all(&shared).unwrap();
    env.ok(&["add", "둘"]);
    let (code, failed) = env.json(&["sync"]);
    assert_eq!(
        (code, failed["error"]["kind"].as_str()),
        (1, Some("Offline"))
    );
    let status = env.ok(&["sync", "status"])["sync"].clone();
    assert_eq!(status["last_error"]["kind"], "Offline");
    assert_eq!(status["to_upload"], 1);
    let text = String::from_utf8(env.run(&["sync", "status"]).stdout).unwrap();
    assert!(
        text.contains("연결: 연결됨") && text.contains("올릴 변경: 1"),
        "{text}"
    );
}

#[test]
fn f004_us4_an_attachment_that_has_not_arrived_is_told_apart() {
    let (mac, phone) = (Env::new(), Env::new());
    let shared = remote(&mac);
    let shot = mac.store.with_file_name("shot.png");
    std::fs::write(&shot, b"png").unwrap();
    mac.ok(&["add", "첨부", "--attach", shot.to_str().unwrap()]);
    connect(&mac, &shared);
    connect(phone_ready(&phone), &shared);

    let path = phone.ok(&["show", "1"])["task"]["attachments"][0]["path"]
        .as_str()
        .unwrap()
        .to_string();
    // The file is on the remote side and not here: it has not arrived yet.
    std::fs::remove_file(phone.store.join(&path)).unwrap();
    let record = std::fs::read_dir(phone.store.with_file_name("state").join("sync"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut value: Value =
        serde_json::from_str(&std::fs::read_to_string(&record).unwrap()).unwrap();
    value["pending"] = serde_json::json!([path]);
    value["files"].as_object_mut().unwrap().remove(&path);
    std::fs::write(&record, value.to_string()).unwrap();

    let shown = phone.ok(&["show", "1"]);
    assert_eq!(shown["task"]["attachments"][0]["exists"], false);
    assert_eq!(shown["task"]["attachments"][0]["pending"], true);
    assert_eq!(
        phone.ok(&["sync", "status"])["sync"]["pending_attachments"],
        1
    );
    let text = String::from_utf8(phone.run(&["show", "1"]).stdout).unwrap();
    assert!(text.contains("(아직 받지 못함)"), "{text}");

    // The next synchronization fetches it.
    phone.ok(&["sync"]);
    let shown = phone.ok(&["show", "1"]);
    assert_eq!(shown["task"]["attachments"][0]["exists"], true);
    assert_eq!(shown["task"]["attachments"][0]["pending"], false);
}

/// A store folder has to exist before it is connected.
fn phone_ready(env: &Env) -> &Env {
    std::fs::create_dir_all(env.store.join("tasks")).unwrap();
    env
}
