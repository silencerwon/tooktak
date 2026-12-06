//! Human-readable and JSON output. See `contracts/cli.md`.

use std::path::Path;

use serde_json::{Value, json};
use tooktak_core::model::format_timestamp;
use tooktak_core::{
    Conflict, Due, Problem, ProblemKind, Reconciled, Store, StoredTask, Timestamp, attach,
    conflicts, query,
};

/// What a successful command produced.
pub enum Outcome {
    Added(StoredTask),
    Shown(StoredTask),
    Listed(Vec<StoredTask>),
    Edited(StoredTask),
    Removed(StoredTask),
    Trashed(Vec<StoredTask>),
    Restored(StoredTask),
    Purged(StoredTask),
    Conflicts(Vec<Conflict>),
    ConflictShown(Box<Conflict>),
    /// The restored task and the name of the copy archived in exchange.
    ConflictRestored(StoredTask, Option<String>),
    /// The names of the deleted copies.
    ConflictsRemoved(Vec<String>),
}

/// What a command reports besides its own result.
#[derive(Default)]
pub struct Extras {
    /// What reconciliation did while the command ran, as JSON and as lines for people.
    reconciled: Vec<(Value, String)>,
    /// Other tasks that had the number the command was given.
    also: Vec<(u32, String)>,
}

impl Extras {
    pub fn collect(store: &Store, also: Vec<(u32, String)>) -> Extras {
        let events = store.take_reconciled();
        // Archived copies are reported by the names `tooktak conflicts` shows.
        let archive = if events
            .iter()
            .any(|e| matches!(e, Reconciled::Merged { .. }))
        {
            store.conflicts().unwrap_or_default()
        } else {
            Vec::new()
        };
        let reconciled = events
            .into_iter()
            .map(|event| match event {
                Reconciled::Renumbered { uid, title, prev_id, id } => (
                    json!({ "kind": "renumbered", "uid": uid, "title": title, "prev_id": prev_id, "id": id }),
                    format!("번호가 겹쳐서 \"{title}\"의 번호를 {prev_id}에서 {id}(으)로 바꿈"),
                ),
                Reconciled::Merged { uid, id, title, files } => {
                    let names: Vec<&str> = archive
                        .iter()
                        .filter(|c| files.contains(&c.file))
                        .map(|c| c.name.as_str())
                        .collect();
                    (
                        json!({ "kind": "merged", "uid": uid, "id": id, "title": title, "conflicts": names }),
                        format!(
                            "{id}번 \"{title}\"의 다른 사본 {}개를 충돌 보관함에 둠 (tooktak conflicts)",
                            files.len()
                        ),
                    )
                }
                Reconciled::KeptAfterTrash { uid, id, title } => (
                    json!({ "kind": "kept_after_trash", "uid": uid, "id": id, "title": title }),
                    format!("{id}번 \"{title}\"은(는) 삭제한 뒤에 고친 내용이 있어서 목록에 남김"),
                ),
                Reconciled::TrashedAfterEdit { uid, id, title } => (
                    json!({ "kind": "trashed_after_edit", "uid": uid, "id": id, "title": title }),
                    format!(
                        "{id}번 \"{title}\"은(는) 고친 뒤에 삭제해서 휴지통에 둠, 고친 내용은 충돌 보관함에 둠"
                    ),
                ),
            })
            .collect();
        Extras { reconciled, also }
    }
}

impl Outcome {
    /// True when the task files and attachments are under `trash/`.
    fn in_trash(&self) -> bool {
        match self {
            Outcome::Removed(_) | Outcome::Trashed(_) => true,
            Outcome::ConflictRestored(stored, _) => stored.task.trashed.is_some(),
            _ => false,
        }
    }
}

impl Failure {
    pub fn input(kind: &'static str, message: impl Into<String>) -> Failure {
        Failure {
            kind,
            message: message.into(),
            exit_code: 2,
        }
    }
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

/// Where to look up a task's attachments. Paths in a trashed task file are not rewritten,
/// so its files are found under `trash/`.
#[derive(Clone, Copy)]
struct Files<'a> {
    root: &'a Path,
    in_trash: bool,
}

impl Files<'_> {
    fn locate(&self, path: &str) -> String {
        if self.in_trash {
            format!("trash/{path}")
        } else {
            path.to_string()
        }
    }

    fn exists(&self, path: &str) -> bool {
        attach::exists(self.root, &self.locate(path))
    }

    fn source_text(&self, stored: &StoredTask) -> Option<String> {
        let path = stored.task.source_text.as_ref()?;
        attach::read_source(self.root, &self.locate(path))
    }
}

fn task_json(stored: &StoredTask, files: Files, now: Timestamp, full: bool) -> Value {
    let task = &stored.task;
    let attachments: Vec<Value> = task
        .attachments
        .iter()
        .map(|path| json!({ "path": path, "exists": files.exists(path) }))
        .collect();
    let mut value = json!({
        "id": task.id,
        "uid": task.uid,
        "prev_ids": task.prev_ids,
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
        value["source_text"] = json!(files.source_text(stored));
    }
    value
}

fn conflict_json(conflict: &Conflict) -> Value {
    json!({
        "name": conflict.name,
        "uid": conflict.uid,
        "id": conflict.current.as_ref().map(|current| current.task.id),
        "title": conflict.current.as_ref().map_or(&conflict.task.title, |c| &c.task.title),
        "updated": format_timestamp(conflict.task.updated),
        "file": conflict.file,
    })
}

/// The fields in which an archived copy differs from the task as it is now.
fn differs(conflict: &Conflict) -> Vec<&'static str> {
    conflict
        .current
        .as_ref()
        .map(|current| conflicts::differing(&conflict.task, &current.task))
        .unwrap_or_default()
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

fn show_text(stored: &StoredTask, files: Files, now: Timestamp) -> String {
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
        let missing = if files.exists(path) {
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
    if let Some(source) = files.source_text(stored) {
        lines.push(String::new());
        lines.push("원문 텍스트:".to_string());
        lines.push(source.trim_end().to_string());
    }
    lines.join("\n")
}

fn list_text(tasks: &[StoredTask], now: Timestamp, empty: &str) -> String {
    if tasks.is_empty() {
        return empty.to_string();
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
    extras: &Extras,
    root: &Path,
    now: Timestamp,
) {
    let files = Files {
        root,
        in_trash: outcome.in_trash(),
    };
    if json_mode {
        let mut value = json!({ "ok": true, "problems": problems_json(problems) });
        value["reconciled"] = extras
            .reconciled
            .iter()
            .map(|(json, _)| json.clone())
            .collect();
        if !extras.also.is_empty() {
            value["also"] = extras
                .also
                .iter()
                .map(|(id, title)| json!({ "id": id, "title": title }))
                .collect();
        }
        match outcome {
            Outcome::Added(stored)
            | Outcome::Shown(stored)
            | Outcome::Edited(stored)
            | Outcome::Removed(stored)
            | Outcome::Restored(stored) => {
                value["task"] = task_json(stored, files, now, true);
            }
            // The files are gone, so only the values read before the deletion are reported.
            Outcome::Purged(stored) => {
                value["task"] = json!({ "id": stored.task.id, "title": stored.task.title });
            }
            Outcome::Listed(tasks) | Outcome::Trashed(tasks) => {
                value["tasks"] = tasks
                    .iter()
                    .map(|stored| task_json(stored, files, now, false))
                    .collect();
            }
            Outcome::Conflicts(all) => {
                value["conflicts"] = all.iter().map(conflict_json).collect();
            }
            Outcome::ConflictShown(conflict) => {
                let copy = StoredTask {
                    task: conflict.task.clone(),
                    file: conflict.file.clone(),
                };
                value["conflict"] = task_json(&copy, files, now, true);
                value["conflict"]["name"] = json!(conflict.name);
                value["current"] = match &conflict.current {
                    Some(current) => task_json(current, files, now, true),
                    None => Value::Null,
                };
                value["differs"] = json!(differs(conflict));
            }
            Outcome::ConflictRestored(stored, exchanged) => {
                value["task"] = task_json(stored, files, now, true);
                value["archived"] = json!(exchanged);
            }
            Outcome::ConflictsRemoved(names) => value["removed"] = json!(names),
        }
        println!("{value}");
        return;
    }
    let named = |verb: &str, stored: &StoredTask| {
        println!("{verb}: #{} {}", stored.task.id, stored.task.title);
    };
    match outcome {
        Outcome::Added(stored) => println!(
            "등록함: #{} {} (순서 {})",
            stored.task.id,
            stored.task.title,
            order_text(stored)
        ),
        Outcome::Shown(stored) => println!("{}", show_text(stored, files, now)),
        Outcome::Listed(tasks) => println!("{}", list_text(tasks, now, "할 일이 없음")),
        Outcome::Edited(stored) => named("수정함", stored),
        Outcome::Removed(stored) => named("휴지통으로 옮김", stored),
        Outcome::Trashed(tasks) => println!("{}", list_text(tasks, now, "휴지통이 비어 있음")),
        Outcome::Restored(stored) => named("복구함", stored),
        Outcome::Purged(stored) => named("영구 삭제함", stored),
        Outcome::Conflicts(all) if all.is_empty() => println!("충돌 보관함이 비어 있음"),
        Outcome::Conflicts(all) => {
            println!("항목  사본의 수정 시각  할 일");
            for conflict in all {
                let owner = match &conflict.current {
                    Some(current) => format!("#{} {}", current.task.id, current.task.title),
                    None => format!("(할 일 없음) {}", conflict.task.title),
                };
                println!(
                    "{:>6}  {}  {owner}",
                    conflict.name,
                    local(conflict.task.updated, now)
                );
            }
        }
        Outcome::ConflictShown(conflict) => {
            let copy = StoredTask {
                task: conflict.task.clone(),
                file: conflict.file.clone(),
            };
            println!("충돌 보관함 {}", conflict.name);
            println!("{}", show_text(&copy, files, now));
            println!();
            match differs(conflict).as_slice() {
                [] => println!("지금의 할 일과 다른 항목: 없음"),
                names => println!("지금의 할 일과 다른 항목: {}", names.join(", ")),
            }
        }
        Outcome::ConflictRestored(stored, exchanged) => {
            named("사본으로 되살림", stored);
            if let Some(name) = exchanged {
                println!("이전 내용은 충돌 보관함의 {name}에 둠");
            }
        }
        Outcome::ConflictsRemoved(names) => {
            println!(
                "충돌 보관함에서 {}개를 지움: {}",
                names.len(),
                names.join(", ")
            );
        }
    }
    for (_, line) in &extras.reconciled {
        eprintln!("정리: {line}");
    }
    for (id, title) in &extras.also {
        eprintln!("참고: #{id} {title}도 예전에 이 번호였음");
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
