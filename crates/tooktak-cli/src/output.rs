//! Human-readable and JSON output. See `contracts/cli.md`.

use std::path::Path;

use serde_json::{Value, json};
use tooktak_core::model::format_timestamp;
use tooktak_core::{Due, Problem, ProblemKind, StoredTask, Timestamp, query};

/// What a successful command produced.
pub enum Outcome {
    Added(StoredTask),
    Shown(StoredTask),
    Listed(Vec<StoredTask>),
}

/// A failure with its JSON identifier, message, and exit code.
pub struct Failure {
    pub kind: &'static str,
    pub message: String,
    pub exit_code: u8,
}

impl From<tooktak_core::Error> for Failure {
    fn from(error: tooktak_core::Error) -> Failure {
        Failure {
            kind: error.kind(),
            message: error.to_string(),
            exit_code: if error.is_input_error() { 2 } else { 1 },
        }
    }
}

fn read_source_text(root: &Path, stored: &StoredTask) -> Option<String> {
    let path = stored.task.source_text.as_ref()?;
    std::fs::read_to_string(root.join(path)).ok()
}

fn task_json(stored: &StoredTask, root: &Path, now: Timestamp, full: bool) -> Value {
    let task = &stored.task;
    let attachments: Vec<Value> = task
        .attachments
        .iter()
        .map(|path| json!({ "path": path, "exists": root.join(path).is_file() }))
        .collect();
    let mut value = json!({
        "id": task.id,
        "title": task.title,
        "status": task.status.as_str(),
        "order": task.order,
        "due": task.due.map(Due::to_file_string),
        "overdue": query::is_overdue(task, now),
        "created": format_timestamp(task.created),
        "updated": format_timestamp(task.updated),
        "completed": task.completed.map(format_timestamp),
        "links": task.links,
        "attachments": attachments,
        "file": stored.file,
    });
    if full {
        value["detail"] = json!(task.detail);
        value["source_text"] = json!(read_source_text(root, stored));
    }
    value
}

fn problems_json(problems: &[Problem]) -> Value {
    problems
        .iter()
        .map(|p| json!({ "kind": p.kind.as_str(), "file": p.file, "message": p.message }))
        .collect()
}

fn local(at: Timestamp, now: Timestamp) -> String {
    at.with_timezone(now.offset())
        .format("%Y-%m-%d %H:%M")
        .to_string()
}

fn due_text(stored: &StoredTask, now: Timestamp) -> String {
    let Some(due) = stored.task.due else {
        return "-".to_string();
    };
    let mut text = match due {
        Due::Date(date) => date.format("%Y-%m-%d").to_string(),
        Due::DateTime(at) => local(at, now),
    };
    if query::is_overdue(&stored.task, now) {
        text.push_str(" (기한 지남)");
    }
    text
}

fn order_text(stored: &StoredTask) -> String {
    stored
        .task
        .order
        .map_or("-".to_string(), |order| order.to_string())
}

fn show_text(stored: &StoredTask, root: &Path, now: Timestamp) -> String {
    let task = &stored.task;
    let mut lines = vec![
        format!("#{} {}", task.id, task.title),
        format!("상태: {}", task.status.label()),
        format!("순서: {}", order_text(stored)),
        format!("마감일: {}", due_text(stored, now)),
        format!("생성: {}", local(task.created, now)),
        format!("수정: {}", local(task.updated, now)),
    ];
    if let Some(completed) = task.completed {
        lines.push(format!("완료: {}", local(completed, now)));
    }
    for link in &task.links {
        lines.push(format!("원문 링크: {link}"));
    }
    for path in &task.attachments {
        let missing = if root.join(path).is_file() {
            ""
        } else {
            " (파일 없음)"
        };
        lines.push(format!("첨부 파일: {path}{missing}"));
    }
    lines.push(format!("파일: {}", stored.file));
    if !task.detail.trim().is_empty() {
        lines.push(String::new());
        lines.push(task.detail.trim_end().to_string());
    }
    if let Some(source) = read_source_text(root, stored) {
        lines.push(String::new());
        lines.push("원문 텍스트:".to_string());
        lines.push(source.trim_end().to_string());
    }
    lines.join("\n")
}

fn list_text(tasks: &[StoredTask], now: Timestamp) -> String {
    if tasks.is_empty() {
        return "할 일이 없음".to_string();
    }
    let mut lines = vec!["번호  순서  상태     마감일  제목".to_string()];
    for stored in tasks {
        lines.push(format!(
            "{:>4}  {:>4}  {}  {}  {}",
            stored.task.id,
            order_text(stored),
            stored.task.status.label(),
            due_text(stored, now),
            stored.task.title
        ));
    }
    lines.join("\n")
}

fn problem_text(problem: &Problem) -> String {
    let label = match problem.kind {
        ProblemKind::Unreadable => "읽을 수 없는 파일",
        ProblemKind::DuplicateId => "번호 중복",
        ProblemKind::MissingAttachment => "첨부 파일 없음",
        ProblemKind::NewerFormat => "더 새로운 포맷 버전",
    };
    format!("문제: {}: {} ({})", problem.file, label, problem.message)
}

/// Prints a successful result. Problems go to standard error in human mode.
pub fn success(
    json_mode: bool,
    outcome: &Outcome,
    problems: &[Problem],
    root: &Path,
    now: Timestamp,
) {
    if json_mode {
        let mut value = json!({ "ok": true, "problems": problems_json(problems) });
        match outcome {
            Outcome::Added(stored) | Outcome::Shown(stored) => {
                value["task"] = task_json(stored, root, now, true);
            }
            Outcome::Listed(tasks) => {
                value["tasks"] = tasks
                    .iter()
                    .map(|stored| task_json(stored, root, now, false))
                    .collect();
            }
        }
        println!("{value}");
        return;
    }
    match outcome {
        Outcome::Added(stored) => println!(
            "등록함: #{} {} (순서 {})",
            stored.task.id,
            stored.task.title,
            order_text(stored)
        ),
        Outcome::Shown(stored) => println!("{}", show_text(stored, root, now)),
        Outcome::Listed(tasks) => println!("{}", list_text(tasks, now)),
    }
    for problem in problems {
        eprintln!("{}", problem_text(problem));
    }
}

/// Prints a failure: JSON on standard output in JSON mode, a message on standard error otherwise.
pub fn failure(json_mode: bool, failure: &Failure) {
    if json_mode {
        let value =
            json!({ "ok": false, "error": { "kind": failure.kind, "message": failure.message } });
        println!("{value}");
    } else {
        eprintln!("오류: {}", failure.message);
    }
}
