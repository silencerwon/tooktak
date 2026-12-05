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
    assert!(text.starts_with(
        "---\ntooktak: 1\nid: 1\ntitle: 치과 예약\nstatus: todo\norder: 1\ndue: 2026-12-10\n"
    ));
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
