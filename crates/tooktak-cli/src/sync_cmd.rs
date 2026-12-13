//! The `sync` commands. See `contracts/cli.md` "새 명령: 동기화" of feature 004.
//!
//! The client secret and the tokens are read from the keychain or typed by the user; they
//! are never taken from arguments or the environment and never printed.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::login;
use crate::secrets::{self, Client};
use tooktak_core::{Store, Timestamp};
use tooktak_drive::dir::{self, DirRemote};
use tooktak_drive::drive::{Drive, in_drive_app_folder};
use tooktak_drive::record::{self, Record};
use tooktak_drive::{Outcome as Synced, Remote, SyncError};

use crate::output::Failure;

/// Overrides the folder that holds the per-device records (tests use it).
const STATE_DIR_ENV: &str = "TOOKTAK_STATE_DIR";

/// The folder for per-device state on this Mac: `~/Library/Application Support/tooktak`.
pub fn state_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(STATE_DIR_ENV).filter(|dir| !dir.is_empty()) {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join("Library/Application Support/tooktak")
}

/// What a `sync` run reports.
pub struct SyncReport {
    pub out: Synced,
    pub duration_ms: u128,
    pub dry_run: bool,
}

/// What `sync connect` reports.
pub struct Connection {
    pub folder: String,
    /// Folders of that name this app can see; more than one is worth telling.
    pub same_name: usize,
    pub report: SyncReport,
}

impl From<SyncError> for Failure {
    fn from(error: SyncError) -> Failure {
        match error {
            SyncError::Store(error) => error.into(),
            other => Failure {
                kind: other.kind(),
                message: other.to_string(),
                exit_code: 1,
            },
        }
    }
}

fn prompt(question: &str, hidden: bool) -> Result<String, Failure> {
    if !std::io::stdin().is_terminal() {
        return Err(Failure::input(
            "ConfirmationRequired",
            "터미널에서 직접 입력해야 함: 이 명령은 값을 인자로 받지 않음",
        ));
    }
    eprint!("{question}");
    let _ = std::io::stderr().flush();
    let echo = |on: &str| {
        let _ = Command::new("stty")
            .arg(on)
            .stdin(Stdio::inherit())
            .status();
    };
    if hidden {
        echo("-echo");
    }
    let mut answer = String::new();
    let read = std::io::stdin().read_line(&mut answer);
    if hidden {
        echo("echo");
        eprintln!();
    }
    read.map_err(|error| Failure::input("ConfirmationRequired", error.to_string()))?;
    Ok(answer.trim().to_string())
}

/// The remote folder of a record, signed in and ready.
fn open_remote(root: &Path, record: &Record) -> Result<Box<dyn Remote>, SyncError> {
    if let Some(path) = record.folder_id.strip_prefix(dir::PREFIX) {
        return Ok(Box::new(DirRemote::new(path)));
    }
    let missing = || SyncError::AuthRequired("키체인에 로그인 정보가 없음".into());
    let client = secrets::client()?.ok_or_else(missing)?;
    let refresh = secrets::token(&record::store_key(root))?.ok_or_else(missing)?;
    let token = login::access_token(&client, &refresh)?;
    Ok(Box::new(Drive::new(token, &record.folder_id)))
}

fn run(
    store: &Store,
    record: &mut Record,
    now: Timestamp,
    dry_run: bool,
) -> Result<SyncReport, Failure> {
    let started = Instant::now();
    let result = open_remote(store.root(), record)
        .inspect_err(|error| {
            if !dry_run {
                tooktak_drive::sync::note_error(record, error, now);
            }
        })
        .and_then(|mut remote| {
            // A long synchronization shows how far it is, on a terminal only.
            let shown = std::io::stderr().is_terminal();
            let mut progress = |done: usize, total: usize| {
                if shown {
                    eprint!("\r동기화 중: {done}/{total}");
                }
            };
            let result = tooktak_drive::sync::sync_with(
                store,
                remote.as_mut(),
                record,
                now,
                dry_run,
                &mut progress,
            );
            if shown {
                // Clears the progress line.
                eprint!("\r\x1b[K");
            }
            result
        });
    if !dry_run {
        // The record is saved after a failure too: it holds what did get through.
        record
            .save(&state_dir(), store.root())
            .map_err(SyncError::from)?;
    }
    let out = result.map_err(|error| {
        let mut failure = Failure::from(error);
        // FR-053: a failed sync says how many local changes are still waiting.
        let waiting = tooktak_drive::record::to_upload(store.root(), record);
        failure.message = format!("{} (올리지 못한 변경: {waiting})", failure.message);
        failure
    })?;
    Ok(SyncReport {
        out,
        duration_ms: started.elapsed().as_millis(),
        dry_run,
    })
}

pub fn sync_now(store: &Store, now: Timestamp, dry_run: bool) -> Result<SyncReport, Failure> {
    let mut record = Record::load(&state_dir(), store.root()).ok_or(SyncError::NotConnected)?;
    run(store, &mut record, now, dry_run)
}

fn client_values() -> Result<Client, Failure> {
    if let Some(client) = secrets::client()? {
        return Ok(client);
    }
    eprintln!("Google Cloud에서 만든 OAuth 클라이언트의 값을 입력함 (키체인에만 보관함)");
    let id = prompt("클라이언트 ID: ", false)?;
    let secret = prompt("클라이언트 보안 비밀 (입력이 보이지 않음): ", true)?;
    if id.is_empty() || secret.is_empty() {
        return Err(Failure::input(
            "ConfirmationRequired",
            "클라이언트 ID와 보안 비밀이 모두 필요함",
        ));
    }
    let client = Client { id, secret };
    secrets::set_client(&client)?;
    Ok(client)
}

fn sign_in(root: &Path, folder: &str, no_browser: bool) -> Result<(String, usize), Failure> {
    let client = client_values()?;
    let refresh = login::authorize(&client, &mut |address| {
        eprintln!("브라우저에서 Google 로그인을 마침: {address}");
        if !no_browser {
            let _ = Command::new("open")
                .arg(address)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    })?;
    secrets::set_token(&record::store_key(root), &refresh)?;
    let token = login::access_token(&client, &refresh)?;
    Ok(Drive::new(token, "").find_or_make_root(folder)?)
}

pub fn connect(
    store: &Store,
    now: Timestamp,
    folder: String,
    no_browser: bool,
    yes: bool,
    local_dir: Option<PathBuf>,
) -> Result<Connection, Failure> {
    let root = store.root();
    let absolute = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    if in_drive_app_folder(&absolute) && !yes {
        eprintln!(
            "저장 폴더가 Google Drive 앱의 동기화 폴더 안에 있음: {}",
            absolute.display()
        );
        eprintln!("Google Drive 앱과 Tooktak이 같은 파일을 함께 올리면 사본이 생길 수 있음");
        let refused = || {
            Failure::input(
                "ConfirmationRequired",
                "저장 폴더가 Google Drive 앱의 동기화 폴더 안에 있음: 계속하려면 --yes 옵션을 사용",
            )
        };
        if !std::io::stdin().is_terminal()
            || !matches!(
                prompt("계속하려면 y 입력: ", false)?.as_str(),
                "y" | "Y" | "yes"
            )
        {
            return Err(refused());
        }
    }
    let (folder_id, name, same_name) = match local_dir {
        Some(path) => {
            std::fs::create_dir_all(&path).map_err(SyncError::from)?;
            let path = std::fs::canonicalize(&path).map_err(SyncError::from)?;
            (
                format!("{}{}", dir::PREFIX, path.display()),
                path.display().to_string(),
                1,
            )
        }
        None => {
            let (id, same_name) = sign_in(root, &folder, no_browser)?;
            (id, folder, same_name)
        }
    };
    // Connecting again to the same folder keeps what is known about it.
    let mut record = Record::load(&state_dir(), root)
        .filter(|record| record.folder_id == folder_id)
        .unwrap_or_else(|| Record::new(root, &folder_id, &name));
    record.save(&state_dir(), root).map_err(SyncError::from)?;
    let report = run(store, &mut record, now, false)?;
    Ok(Connection {
        folder: name,
        same_name,
        report,
    })
}

pub fn disconnect(store: &Store, forget_client: bool) -> Result<(), Failure> {
    let root = store.root();
    let local = Record::load(&state_dir(), root)
        .is_some_and(|record| record.folder_id.starts_with(dir::PREFIX));
    if !local {
        secrets::forget_token(&record::store_key(root))?;
    }
    if forget_client {
        secrets::forget_client()?;
    }
    Record::delete(&state_dir(), root).map_err(SyncError::from)?;
    Ok(())
}
