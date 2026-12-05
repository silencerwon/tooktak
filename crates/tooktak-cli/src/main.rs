//! `tooktak` command-line entry point. Parses arguments, calls the core, prints the result.

mod args;
mod output;

use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use tooktak_core::{Filter, NewTask, Problem, Store, TaskEdit, Timestamp, query, validate};

use args::{Cli, Command};
use output::{Failure, Outcome};

struct Done {
    outcome: Outcome,
    problems: Vec<Problem>,
    root: PathBuf,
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
            Ok(Done {
                outcome: Outcome::Added(stored),
                problems,
                root,
            })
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
            let report = Store::open(&root)?.load()?;
            let tasks = query::select(&report.tasks, &filter, now)
                .into_iter()
                .cloned()
                .collect();
            Ok(Done {
                outcome: Outcome::Listed(tasks),
                problems: report.problems,
                root,
            })
        }
        Command::Show { id } => {
            let (stored, problems) = Store::open(&root)?.get(id)?;
            Ok(Done {
                outcome: Outcome::Shown(stored),
                problems,
                root,
            })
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
            Ok(Done {
                outcome: Outcome::Edited(stored),
                problems,
                root,
            })
        }
        Command::Rm { id } => {
            let store = Store::open(&root)?;
            let stored = store.remove(id)?;
            let problems = store.load()?.problems;
            Ok(Done {
                outcome: Outcome::Removed(stored),
                problems,
                root,
            })
        }
        Command::Trash { search } => {
            let report = Store::open(&root)?.trashed()?;
            let matches = query::title_matcher(search.as_deref());
            let tasks = report
                .tasks
                .into_iter()
                .filter(|stored| matches(&stored.task.title))
                .collect();
            Ok(Done {
                outcome: Outcome::Trashed(tasks),
                problems: report.problems,
                root,
            })
        }
        Command::Restore { id } => {
            let store = Store::open(&root)?;
            let stored = store.restore(id)?;
            let problems = store.load()?.problems;
            Ok(Done {
                outcome: Outcome::Restored(stored),
                problems,
                root,
            })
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
            Ok(Done {
                outcome: Outcome::Purged(stored),
                problems: Vec::new(),
                root,
            })
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json_mode = cli.json;
    let now = chrono::Local::now().fixed_offset();
    match run(cli, now) {
        Ok(done) => {
            output::success(json_mode, &done.outcome, &done.problems, &done.root, now);
            ExitCode::SUCCESS
        }
        Err(failure) => {
            output::failure(json_mode, &failure);
            ExitCode::from(failure.exit_code)
        }
    }
}
