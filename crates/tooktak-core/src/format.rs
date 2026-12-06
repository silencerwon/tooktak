//! Front matter and body parsing/serialization. See `contracts/file-format.md`.

use serde_yaml_ng::{Mapping, Value};

use crate::model::{
    Due, FORMAT_VERSION, Status, TITLE_MAX_CHARS, Task, format_timestamp, parse_timestamp,
};
use crate::{Timestamp, uid};

/// A parsed task file. Values the file may omit are optional.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub id: Option<u32>,
    pub uid: Option<String>,
    pub version: Option<u32>,
    pub title: String,
    pub status: Status,
    pub order: Option<u32>,
    pub due: Option<Due>,
    pub created: Option<Timestamp>,
    pub updated: Option<Timestamp>,
    pub completed: Option<Timestamp>,
    pub links: Vec<String>,
    pub attachments: Vec<String>,
    pub source_text: Option<String>,
    pub prev_ids: Vec<u32>,
    pub trashed: Option<Timestamp>,
    pub extra: Mapping,
    pub detail: String,
}

impl Parsed {
    /// Converts into a task. Fails when the number or the timestamps are missing.
    pub fn into_task(self) -> Result<Task, String> {
        let uid = self.effective_uid();
        Ok(Task {
            id: self.id.ok_or("id가 없음")?,
            uid,
            title: self.title,
            detail: self.detail,
            status: self.status,
            order: self.order,
            due: self.due,
            links: self.links,
            attachments: self.attachments,
            source_text: self.source_text,
            created: self.created.ok_or("created가 없음")?,
            updated: self.updated.ok_or("updated가 없음")?,
            completed: self.completed,
            prev_ids: self.prev_ids,
            trashed: self.trashed,
            format_version: self.version.unwrap_or(FORMAT_VERSION),
            extra: self.extra,
        })
    }

    /// The identifier written in the file, or the one derived from its content.
    pub fn effective_uid(&self) -> String {
        self.uid.clone().unwrap_or_else(|| {
            uid::derived(
                self.id.zip(self.created.map(format_timestamp)),
                &self.title,
                &self.detail,
            )
        })
    }
}

/// Splits a file into front matter YAML and body.
fn split(text: &str) -> Result<(&str, &str), String> {
    let rest = text
        .strip_prefix("---\r\n")
        .or_else(|| text.strip_prefix("---\n"))
        .ok_or("첫 줄이 ---가 아님")?;
    let mut position = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            return Ok((&rest[..position], &rest[position + line.len()..]));
        }
        position += line.len();
    }
    Err("프론트매터가 닫히지 않음".to_string())
}

/// Removes `key` from the mapping. An explicit null counts as absent.
fn take(mapping: &mut Mapping, key: &str) -> Option<Value> {
    mapping.shift_remove(key).filter(|value| !value.is_null())
}

fn text(value: Value, key: &str) -> Result<String, String> {
    match value {
        Value::String(text) => Ok(text),
        _ => Err(format!("{key}의 값이 문자열이 아님")),
    }
}

fn positive(value: Value, key: &str) -> Result<u32, String> {
    value
        .as_u64()
        .and_then(|number| u32::try_from(number).ok())
        .filter(|number| *number >= 1)
        .ok_or_else(|| format!("{key}의 값이 1 이상의 정수가 아님"))
}

fn timestamp(value: Value, key: &str) -> Result<Timestamp, String> {
    parse_timestamp(&text(value, key)?).ok_or_else(|| format!("{key}의 값이 RFC 3339 시각이 아님"))
}

fn relative_path(raw: String, key: &str) -> Result<String, String> {
    let outside =
        raw.is_empty() || raw.starts_with('/') || raw.split(['/', '\\']).any(|part| part == "..");
    if outside {
        Err(format!("{key}의 경로가 저장 폴더 밖을 가리킴: {raw}"))
    } else {
        Ok(raw)
    }
}

fn text_list(value: Value, key: &str) -> Result<Vec<String>, String> {
    match value {
        Value::Sequence(items) => items.into_iter().map(|item| text(item, key)).collect(),
        _ => Err(format!("{key}의 값이 목록이 아님")),
    }
}

/// Parses a task file. The error is a message for the problem report.
pub fn parse(text_input: &str) -> Result<Parsed, String> {
    let (yaml, body) = split(text_input)?;
    let mut mapping = match serde_yaml_ng::from_str::<Value>(yaml) {
        Ok(Value::Mapping(mapping)) => mapping,
        Ok(_) => return Err("프론트매터가 매핑이 아님".to_string()),
        Err(error) => return Err(format!("YAML 문법 오류: {error}")),
    };

    let version = take(&mut mapping, "tooktak")
        .map(|v| positive(v, "tooktak"))
        .transpose()?;
    let id = take(&mut mapping, "id")
        .map(|v| positive(v, "id"))
        .transpose()?;
    let uid = take(&mut mapping, "uid")
        .map(|v| {
            text(v, "uid")
                .and_then(|raw| uid::normalize(&raw).ok_or("uid의 값이 UUID가 아님".to_string()))
        })
        .transpose()?;
    let title = text(take(&mut mapping, "title").ok_or("title이 없음")?, "title")?;
    let title = title.trim().to_string();
    if title.is_empty() || title.chars().count() > TITLE_MAX_CHARS {
        return Err("title이 1~200자가 아님".to_string());
    }
    let status = match take(&mut mapping, "status") {
        None => Status::Todo,
        Some(value) => {
            let raw = text(value, "status")?;
            Status::parse(&raw).ok_or_else(|| format!("status의 값을 알 수 없음: {raw}"))?
        }
    };
    let order = take(&mut mapping, "order")
        .map(|v| positive(v, "order"))
        .transpose()?;
    let due = match take(&mut mapping, "due") {
        None => None,
        Some(value) => {
            let raw = text(value, "due")?;
            Some(Due::parse_file(&raw).ok_or_else(|| format!("due의 값을 해석할 수 없음: {raw}"))?)
        }
    };
    let created = take(&mut mapping, "created")
        .map(|v| timestamp(v, "created"))
        .transpose()?;
    let updated = take(&mut mapping, "updated")
        .map(|v| timestamp(v, "updated"))
        .transpose()?;
    let completed = take(&mut mapping, "completed")
        .map(|v| timestamp(v, "completed"))
        .transpose()?;
    let links = take(&mut mapping, "links")
        .map(|v| text_list(v, "links"))
        .transpose()?;
    let attachments = take(&mut mapping, "attachments")
        .map(|v| text_list(v, "attachments"))
        .transpose()?
        .unwrap_or_default()
        .into_iter()
        .map(|path| relative_path(path, "attachments"))
        .collect::<Result<Vec<_>, _>>()?;
    let source_text = take(&mut mapping, "source_text")
        .map(|v| text(v, "source_text").and_then(|path| relative_path(path, "source_text")))
        .transpose()?;

    let prev_ids = match take(&mut mapping, "prev_ids") {
        None => Vec::new(),
        Some(Value::Sequence(items)) => {
            let mut ids = items
                .into_iter()
                .map(|item| positive(item, "prev_ids"))
                .collect::<Result<Vec<_>, _>>()?;
            ids.sort_unstable();
            ids.dedup();
            ids
        }
        Some(_) => return Err("prev_ids의 값이 목록이 아님".to_string()),
    };
    let trashed = take(&mut mapping, "trashed")
        .map(|v| timestamp(v, "trashed"))
        .transpose()?;

    Ok(Parsed {
        id,
        uid,
        version,
        title,
        status,
        order,
        due,
        created,
        updated,
        completed,
        links: links.unwrap_or_default(),
        attachments,
        source_text,
        prev_ids,
        trashed,
        extra: mapping,
        detail: body.to_string(),
    })
}

fn put(mapping: &mut Mapping, key: &str, value: impl Into<Value>) {
    mapping.insert(Value::String(key.to_string()), value.into());
}

fn list(items: &[String]) -> Value {
    Value::Sequence(items.iter().cloned().map(Value::String).collect())
}

/// Serializes a task. Known keys come first in a fixed order, unknown keys follow.
pub fn serialize(task: &Task) -> String {
    let mut mapping = Mapping::new();
    put(&mut mapping, "tooktak", u64::from(task.format_version));
    put(&mut mapping, "id", u64::from(task.id));
    put(&mut mapping, "uid", task.uid.clone());
    put(&mut mapping, "title", task.title.clone());
    put(&mut mapping, "status", task.status.as_str());
    if let Some(order) = task.order {
        put(&mut mapping, "order", u64::from(order));
    }
    if let Some(due) = task.due {
        put(&mut mapping, "due", due.to_file_string());
    }
    put(&mut mapping, "created", format_timestamp(task.created));
    put(&mut mapping, "updated", format_timestamp(task.updated));
    if let Some(completed) = task.completed {
        put(&mut mapping, "completed", format_timestamp(completed));
    }
    if !task.links.is_empty() {
        put(&mut mapping, "links", list(&task.links));
    }
    if !task.attachments.is_empty() {
        put(&mut mapping, "attachments", list(&task.attachments));
    }
    if let Some(path) = &task.source_text {
        put(&mut mapping, "source_text", path.clone());
    }
    if !task.prev_ids.is_empty() {
        let ids = task.prev_ids.iter().map(|id| Value::from(u64::from(*id)));
        put(&mut mapping, "prev_ids", Value::Sequence(ids.collect()));
    }
    if let Some(trashed) = task.trashed {
        put(&mut mapping, "trashed", format_timestamp(trashed));
    }
    for (key, value) in &task.extra {
        mapping.insert(key.clone(), value.clone());
    }
    let yaml = serde_yaml_ng::to_string(&mapping).expect("a mapping of plain values serializes");
    format!("---\n{yaml}---\n{}", task.detail)
}

#[cfg(test)]
#[path = "format_tests.rs"]
mod tests;
