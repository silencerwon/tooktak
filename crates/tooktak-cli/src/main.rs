//! `tooktak` command-line entry point. Parses arguments, calls the core, prints the result.

mod args;
mod login;
mod output;
mod secrets;
mod sync_cmd;

use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use tooktak_core::{Filter, NewTask, Problem, Store, TaskEdit, Timestamp, query, validate};

use args::{Cli, Command, ConflictAction, SyncAction};
use output::{Failure, Outcome};

struct Done {
    outcome: Outcome,
    problems: Vec<Problem>,
    store: Store,
    /// Other tasks that had the number this command was given.
    also: Vec<(u32, String)>,
}

fn store_path(store: Option<PathBuf>) -> Result<PathBuf, Failure> {
    store
        .filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| Failure {
            kind: "StoreNotSet",
            message:
                "저장 폴더를 지정해야 함: --store <경로> 옵션이나 환경 변수 TOOKTAK_STORE를 사용"
                    .to_string(),
            exit_code: 2,
        })
}

/// Ends a non-empty detail with a newline so that the task file is a well-formed text file.
fn with_final_newline(mut detail: String) -> String {
    if !detail.is_empty() && !detail.ends_with('\n') {
        detail.push('\n');
    }
    detail
}

/// Reads the source text from `--source-text` or `--source-file` (`-` is standard input).
fn source_text(text: Option<String>, file: Option<PathBuf>) -> Result<Option<String>, Failure> {
    let Some(file) = file else {
        return Ok(text);
    };
    let bytes = if file == Path::new("-") {
        let mut bytes = Vec::new();
        std::io::stdin().read_to_end(&mut bytes).map(|_| bytes)
    } else {
        std::fs::read(&file)
    };
    let unreadable = |reason: String| {
        Failure::input(
            "SourceFileUnreadable",
            format!(
                "원문 텍스트 파일을 읽을 수 없음: {} ({reason})",
                file.display()
            ),
        )
    };
    let bytes = bytes.map_err(|error| unreadable(error.to_string()))?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| unreadable("UTF-8이 아님".to_string()))
}

/// Asks before a deletion that cannot be undone. Refuses when nobody can answer.
fn confirm_purge(id: u32, title: &str) -> Result<(), Failure> {
    let refused = |message: &str| Failure::input("ConfirmationRequired", message);
    if !std::io::stdin().is_terminal() {
        return Err(refused(
            "영구 삭제는 되돌릴 수 없음: 확인 질문 없이 실행하려면 --yes 옵션을 사용",
        ));
    }
    eprint!("#{id} {title}을(를) 영구 삭제함. 되돌릴 수 없음. 계속하려면 y 입력: ");
    let _ = std::io::stderr().flush();
    let mut answer = String::new();
    let _ = std::io::stdin().read_line(&mut answer);
    if matches!(answer.trim(), "y" | "Y" | "yes") {
        Ok(())
    } else {
        Err(refused("영구 삭제를 취소함"))
    }
}

impl Done {
    fn new(outcome: Outcome, problems: Vec<Problem>, store: Store) -> Done {
        Done {
            outcome,
            problems,
            store,
            also: Vec::new(),
        }
    }

    /// Notes the other tasks that had number `id` before they were renumbered.
    fn with_also(mut self, id: u32) -> Result<Done, Failure> {
        self.also = self.store.renumbered_from(id)?;
        Ok(self)
    }
}

fn run(cli: Cli, now: Timestamp) -> Result<Done, Failure> {
    let root = store_path(cli.store)?;
    match cli.command {
        Command::Add {
            title,
            detail,
            order,
            due,
            status,
            link,
            attach,
            source_text: text,
            source_file,
        } => {
            let new = NewTask {
                title,
                detail: detail.map(with_final_newline).unwrap_or_default(),
                status: status.as_deref().map(validate::status).transpose()?,
                order,
                due: due
                    .as_deref()
                    .map(|raw| validate::due(raw, now))
                    .transpose()?,
                links: link,
                attach,
                source_text: source_text(text, source_file)?,
            };
            // Validate before the store folder is created so that a rejected command changes nothing.
            new.validate()?;
            let store = Store::open_or_create(&root)?;
            let stored = store.add(new, now)?;
            let problems = store.load()?.problems;
            Ok(Done::new(Outcome::Added(stored), problems, store))
        }
        Command::List {
            status,
            due,
            all,
            search,
        } => {
            let filter = Filter {
                statuses: status
                    .iter()
                    .map(|raw| validate::status(raw))
                    .collect::<Result<Vec<_>, _>>()?,
                due: due.as_deref().map(validate::due_filter).transpose()?,
                all,
                search,
            };
            let store = Store::open(&root)?;
            let report = store.load()?;
            let tasks = query::select(&report.tasks, &filter, now)
                .into_iter()
                .cloned()
                .collect();
            Ok(Done::new(Outcome::Listed(tasks), report.problems, store))
        }
        Command::Show { id } => {
            let store = Store::open(&root)?;
            let (stored, problems) = store.get(id)?;
            Done::new(Outcome::Shown(stored), problems, store).with_also(id)
        }
        Command::Edit {
            id,
            title,
            detail,
            order,
            due,
            no_due,
            status,
            link,
            attach,
            source_text: text,
            source_file,
            no_source_text,
            remove_link,
            detach,
        } => {
            let due = match due {
                Some(raw) => Some(Some(validate::due(&raw, now)?)),
                None => no_due.then_some(None),
            };
            let source = match source_text(text, source_file)? {
                Some(text) => Some(Some(text)),
                None => no_source_text.then_some(None),
            };
            let edit = TaskEdit {
                title,
                detail: detail.map(with_final_newline),
                status: status.as_deref().map(validate::status).transpose()?,
                order,
                due,
                add_links: link,
                remove_links: remove_link,
                attach,
                detach,
                source_text: source,
            };
            if edit.is_empty() {
                return Err(Failure::input(
                    "NothingToEdit",
                    "수정할 항목을 하나 이상 지정해야 함 (예: --title, --order, --due, --status)",
                ));
            }
            let store = Store::open(&root)?;
            let stored = store.edit(id, edit, now)?;
            let problems = store.load()?.problems;
            Done::new(Outcome::Edited(stored), problems, store).with_also(id)
        }
        Command::Rm { id } => {
            let store = Store::open(&root)?;
            let stored = store.remove(id, now)?;
            let problems = store.load()?.problems;
            Done::new(Outcome::Removed(stored), problems, store).with_also(id)
        }
        Command::Trash { search } => {
            let store = Store::open(&root)?;
            let report = store.trashed()?;
            let matches = query::title_matcher(search.as_deref());
            let tasks = report
                .tasks
                .into_iter()
                .filter(|stored| matches(&stored.task.title))
                .collect();
            Ok(Done::new(Outcome::Trashed(tasks), report.problems, store))
        }
        Command::Restore { id } => {
            let store = Store::open(&root)?;
            let stored = store.restore(id)?;
            let problems = store.load()?.problems;
            Ok(Done::new(Outcome::Restored(stored), problems, store))
        }
        Command::Purge { id, yes } => {
            let store = Store::open(&root)?;
            let trashed = store.trashed()?;
            let found = trashed.tasks.iter().find(|stored| stored.task.id == id);
            let title = found
                .map(|stored| stored.task.title.clone())
                .ok_or(tooktak_core::Error::TaskNotFound(id))?;
            if !yes {
                confirm_purge(id, &title)?;
            }
            let stored = store.purge(id)?;
            Ok(Done::new(Outcome::Purged(stored), Vec::new(), store))
        }
        Command::Conflicts { action } => {
            let store = Store::open(&root)?;
            let outcome = match action {
                None => Outcome::Conflicts(store.conflicts()?),
                Some(ConflictAction::Show { name }) => {
                    Outcome::ConflictShown(Box::new(store.conflict(&name)?))
                }
                Some(ConflictAction::Restore { name }) => {
                    let (stored, exchanged) = store.restore_conflict(&name, now)?;
                    Outcome::ConflictRestored(stored, exchanged)
                }
                Some(ConflictAction::Remove { name, all, yes }) => {
                    if !yes {
                        return Err(Failure::input(
                            "ConfirmationRequired",
                            "충돌 보관함의 사본을 지우면 되돌릴 수 없음: 지우려면 --yes 옵션을 사용",
                        ));
                    }
                    match name {
                        Some(name) if !all => {
                            Outcome::ConflictsRemoved(vec![store.remove_conflict(&name)?.name])
                        }
                        _ => {
                            let names = store.conflicts()?.into_iter().map(|c| c.name).collect();
                            store.remove_all_conflicts()?;
                            Outcome::ConflictsRemoved(names)
                        }
                    }
                }
            };
            Ok(Done::new(outcome, Vec::new(), store))
        }
        Command::Sync { action, dry_run } => {
            let store = Store::open(&root)?;
            let outcome = match action {
                None => Outcome::Synced(Box::new(sync_cmd::sync_now(&store, now, dry_run)?)),
                Some(SyncAction::Status) => {
                    // Reconciliation runs first, as it does for every command.
                    store.load()?;
                    Outcome::SyncStatus
                }
                Some(SyncAction::Connect {
                    folder,
                    no_browser,
                    yes,
                    local_dir,
                }) => Outcome::Connected(Box::new(sync_cmd::connect(
                    &store, now, folder, no_browser, yes, local_dir,
                )?)),
                Some(SyncAction::Disconnect { forget_client }) => {
                    sync_cmd::disconnect(&store, forget_client)?;
                    Outcome::Disconnected
                }
            };
            Ok(Done::new(outcome, Vec::new(), store))
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json_mode = cli.json;
    let now = chrono::Local::now().fixed_offset();
    match run(cli, now) {
        Ok(mut done) => {
            let extras = output::Extras::collect(&done.store, &mut done.outcome, done.also);
            let exit = done.outcome.exit_code();
            output::success(
                json_mode,
                &done.outcome,
                &done.problems,
                &extras,
                done.store.root(),
                now,
            );
            ExitCode::from(exit)
        }
        Err(failure) => {
            output::failure(json_mode, &failure);
            ExitCode::from(failure.exit_code)
        }
    }
}
