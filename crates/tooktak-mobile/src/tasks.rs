//! Reading and changing tasks. See `contracts/mobile-api.md` "조회" and "바꾸기".

use std::path::PathBuf;

use tooktak_core::model::Due;
use tooktak_core::{Error, validate};
use tooktak_core::{Filter, NewTask, Status, StoredTask, TaskEdit, Timestamp, attach, query};

use crate::{MobileError, Tooktak, now};

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TaskStatus {
    Inbox,
    Todo,
    Doing,
    Done,
    Cancelled,
}

impl From<Status> for TaskStatus {
    fn from(status: Status) -> TaskStatus {
        match status {
            Status::Inbox => TaskStatus::Inbox,
            Status::Todo => TaskStatus::Todo,
            Status::Doing => TaskStatus::Doing,
            Status::Done => TaskStatus::Done,
            Status::Cancelled => TaskStatus::Cancelled,
        }
    }
}

impl From<TaskStatus> for Status {
    fn from(status: TaskStatus) -> Status {
        match status {
            TaskStatus::Inbox => Status::Inbox,
            TaskStatus::Todo => Status::Todo,
            TaskStatus::Doing => Status::Doing,
            TaskStatus::Done => Status::Done,
            TaskStatus::Cancelled => Status::Cancelled,
        }
    }
}

/// `tooktak_core::query::DueState`, carried as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DueState {
    None,
    Later,
    Today,
    Overdue,
}

impl From<query::DueState> for DueState {
    fn from(state: query::DueState) -> DueState {
        match state {
            query::DueState::None => DueState::None,
            query::DueState::Later => DueState::Later,
            query::DueState::Today => DueState::Today,
            query::DueState::Overdue => DueState::Overdue,
        }
    }
}

/// One line of a list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TaskRow {
    pub id: u32,
    pub title: String,
    pub status: TaskStatus,
    /// The due date as task files write it.
    pub due: Option<String>,
    pub due_state: DueState,
    pub has_attachments: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Attachment {
    pub name: String,
    /// Absolute path on this device.
    pub path: String,
    /// False while the file has not been downloaded yet.
    pub present: bool,
    pub is_image: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TaskDetail {
    pub row: TaskRow,
    pub detail: String,
    pub source_text: Option<String>,
    pub links: Vec<String>,
    pub attachments: Vec<Attachment>,
    pub prev_ids: Vec<u32>,
    pub created: String,
    pub updated: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Enum)]
pub enum DueChange {
    #[default]
    Keep,
    Clear,
    /// `YYYY-MM-DD` or `YYYY-MM-DD HH:MM`.
    Set {
        value: String,
    },
}

/// What a form sends. See `data-model.md` "TaskInput" for what each field means when a
/// task is registered and when it is edited.
#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct TaskInput {
    #[uniffi(default = None)]
    pub title: Option<String>,
    #[uniffi(default = None)]
    pub due: Option<DueChange>,
    #[uniffi(default = None)]
    pub detail: Option<String>,
    #[uniffi(default = None)]
    pub status: Option<TaskStatus>,
    #[uniffi(default = None)]
    pub source_text: Option<String>,
    /// Absolute paths of files to copy into the store.
    #[uniffi(default = [])]
    pub attach: Vec<String>,
}

const IMAGE_EXTENSIONS: [&str; 7] = ["jpg", "jpeg", "png", "gif", "webp", "heic", "heif"];

fn is_image(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, ext)| IMAGE_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
}

pub(crate) fn row(stored: &StoredTask, now: Timestamp) -> TaskRow {
    let task = &stored.task;
    TaskRow {
        id: task.id,
        title: task.title.clone(),
        status: task.status.into(),
        due: task.due.map(Due::to_file_string),
        due_state: query::due_state(task, now).into(),
        has_attachments: !task.attachments.is_empty(),
    }
}

impl Tooktak {
    fn due(&self, change: Option<DueChange>, now: Timestamp) -> Result<Option<Option<Due>>, Error> {
        Ok(match change.unwrap_or_default() {
            DueChange::Keep => None,
            DueChange::Clear => Some(None),
            DueChange::Set { value } => Some(Some(validate::due(&value, now)?)),
        })
    }
}

#[uniffi::export]
impl Tooktak {
    /// The unfinished tasks in the order of the list, or the finished ones, latest first.
    pub fn list(&self, finished: bool) -> Result<Vec<TaskRow>, MobileError> {
        let now = now();
        let tasks = self.store.load()?.tasks;
        let selected = if finished {
            query::finished(&tasks)
        } else {
            query::select(&tasks, &Filter::default(), now)
        };
        Ok(selected
            .into_iter()
            .map(|stored| row(stored, now))
            .collect())
    }

    pub fn show(&self, id: u32) -> Result<TaskDetail, MobileError> {
        let (stored, _) = self.store.get(id)?;
        let root = self.store.root();
        let task = &stored.task;
        let attachments = task
            .attachments
            .iter()
            .map(|relative| {
                let name = attach::file_name(relative);
                Attachment {
                    path: root.join(relative).to_string_lossy().into_owned(),
                    present: attach::exists(root, relative),
                    is_image: is_image(&name),
                    name,
                }
            })
            .collect();
        Ok(TaskDetail {
            row: row(&stored, now()),
            detail: task.detail.clone(),
            source_text: task
                .source_text
                .as_ref()
                .and_then(|path| attach::read_source(root, path)),
            links: task.links.clone(),
            attachments,
            prev_ids: task.prev_ids.clone(),
            created: task.created.to_rfc3339(),
            updated: task.updated.to_rfc3339(),
        })
    }

    pub fn trashed(&self) -> Result<Vec<TaskRow>, MobileError> {
        let now = now();
        let tasks = self.store.trashed()?.tasks;
        Ok(tasks.iter().map(|stored| row(stored, now)).collect())
    }

    pub fn add(&self, input: TaskInput) -> Result<TaskRow, MobileError> {
        let now = now();
        let new = NewTask {
            title: input.title.unwrap_or_default(),
            detail: input.detail.unwrap_or_default(),
            status: input.status.map(Status::from),
            due: self.due(input.due, now)?.flatten(),
            attach: input.attach.into_iter().map(PathBuf::from).collect(),
            source_text: input.source_text.filter(|text| !text.is_empty()),
            ..NewTask::default()
        };
        Ok(row(&self.store.add(new, now)?, now))
    }

    pub fn edit(&self, id: u32, input: TaskInput) -> Result<TaskRow, MobileError> {
        let now = now();
        let edit = TaskEdit {
            title: input.title,
            detail: input.detail,
            status: input.status.map(Status::from),
            due: self.due(input.due, now)?,
            ..TaskEdit::default()
        };
        Ok(row(&self.store.edit(id, edit, now)?, now))
    }

    /// `edit` with nothing but a status: what the list does when a task is ticked.
    pub fn set_status(&self, id: u32, status: TaskStatus) -> Result<TaskRow, MobileError> {
        let now = now();
        let edit = TaskEdit {
            status: Some(status.into()),
            ..TaskEdit::default()
        };
        Ok(row(&self.store.edit(id, edit, now)?, now))
    }

    /// Moves the task to the trash.
    pub fn remove(&self, id: u32) -> Result<TaskRow, MobileError> {
        let now = now();
        Ok(row(&self.store.remove(id, now)?, now))
    }

    pub fn restore(&self, id: u32) -> Result<TaskRow, MobileError> {
        Ok(row(&self.store.restore(id)?, now()))
    }
}
