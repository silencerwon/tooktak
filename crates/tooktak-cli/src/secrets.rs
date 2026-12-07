//! The values kept in the macOS keychain. See `data-model.md` "보안 저장소의 항목" of
//! feature 004. Nothing here is ever written to a file, a log or the output of a command.

use keyring::Entry;
use serde::{Deserialize, Serialize};

use tooktak_drive::SyncError;

const SERVICE: &str = "tooktak-drive";
const CLIENT: &str = "client";

/// The OAuth client the user made in their own Google Cloud project.
#[derive(Clone, Serialize, Deserialize)]
pub struct Client {
    pub id: String,
    pub secret: String,
}

fn unavailable(error: keyring::Error) -> SyncError {
    SyncError::Keychain(error.to_string())
}

fn read(account: &str) -> Result<Option<String>, SyncError> {
    match Entry::new(SERVICE, account)
        .map_err(unavailable)?
        .get_password()
    {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(unavailable(error)),
    }
}

fn write(account: &str, value: &str) -> Result<(), SyncError> {
    Entry::new(SERVICE, account)
        .and_then(|entry| entry.set_password(value))
        .map_err(unavailable)
}

fn forget(account: &str) -> Result<(), SyncError> {
    match Entry::new(SERVICE, account)
        .map_err(unavailable)?
        .delete_credential()
    {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(unavailable(error)),
    }
}

fn token_account(store_key: &str) -> String {
    format!("token:{store_key}")
}

pub fn client() -> Result<Option<Client>, SyncError> {
    Ok(read(CLIENT)?.and_then(|text| serde_json::from_str(&text).ok()))
}

pub fn set_client(client: &Client) -> Result<(), SyncError> {
    let text =
        serde_json::to_string(client).map_err(|error| SyncError::Keychain(error.to_string()))?;
    write(CLIENT, &text)
}

pub fn forget_client() -> Result<(), SyncError> {
    forget(CLIENT)
}

/// The refresh token of a store folder.
pub fn token(store_key: &str) -> Result<Option<String>, SyncError> {
    read(&token_account(store_key))
}

pub fn set_token(store_key: &str, token: &str) -> Result<(), SyncError> {
    write(&token_account(store_key), token)
}

pub fn forget_token(store_key: &str) -> Result<(), SyncError> {
    forget(&token_account(store_key))
}
