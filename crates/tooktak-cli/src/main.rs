//! `tooktak` command-line entry point. Parses arguments, calls the core, prints the result.

mod args;
mod output;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use tooktak_core::{Filter, NewTask, Problem, Store, Timestamp, query, validate};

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

fn run(cli: Cli, now: Timestamp) -> Result<Done, Failure> {
    let root = store_path(cli.store)?;
    match cli.command {
        Command::Add {
            title,
            detail,
            order,
            due,
            status,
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
        Command::List { status, due, all } => {
            let filter = Filter {
                statuses: status
                    .iter()
                    .map(|raw| validate::status(raw))
                    .collect::<Result<Vec<_>, _>>()?,
                due: due.as_deref().map(validate::due_filter).transpose()?,
                all,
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
