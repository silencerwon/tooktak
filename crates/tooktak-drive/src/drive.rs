//! The remote folder on Google Drive (API v3). Only files this app made are visible to it
//! (`drive.file`), so one listing returns the whole Tooktak folder.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tooktak_core::reconcile::sha256_hex;
use tooktak_core::syncplan::RemoteFile;

use crate::oauth::{agent, offline};
use crate::{Remote, SyncError};

const API: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const FOLDER: &str = "application/vnd.google-apps.folder";
const FILE_FIELDS: &str = "id,name,parents,mimeType,sha256Checksum,createdTime";
/// Google asks for the resumable upload above this size.
const SIMPLE_LIMIT: usize = 5 * 1024 * 1024;
const DOWNLOAD_LIMIT: u64 = 4 * 1024 * 1024 * 1024;
/// Requests in flight at once when several files are sent, fetched or removed.
const WORKERS: usize = 8;
/// How often a request is sent before a busy answer counts as a failure.
const ATTEMPTS: u64 = 6;

/// Runs `work` for every item on up to `WORKERS` threads. The results keep the order of
/// the items.
fn parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else { break };
                    let result = work(item);
                    if let Ok(mut done) = done.lock() {
                        done.push((index, result));
                    }
                }
            });
        }
    });
    let mut done = done
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

/// True when Google refused a request only because too many were sent at once.
fn rate_limited(body: &Value) -> bool {
    body["error"]["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|error| error["reason"].as_str())
        .any(|reason| reason == "rateLimitExceeded" || reason == "userRateLimitExceeded")
}

/// How long to wait before the next attempt: 1, 2, 4, 8, 16 seconds, plus up to a second
/// so that requests sent together do not come back together.
fn pause(attempt: u64) -> Duration {
    let spread = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| u64::from(since.subsec_millis()));
    Duration::from_millis((1000 << (attempt - 1).min(4)) + spread)
}

/// One entry of a listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub parent: Option<String>,
    pub folder: bool,
    /// Missing for files Drive computed no hash for.
    pub hash: Option<String>,
    pub created: String,
}

fn item(value: &Value) -> Option<Item> {
    let text = |name: &str| value[name].as_str().map(str::to_string);
    let kind = text("mimeType").unwrap_or_default();
    // Google's own document types have no content to synchronize.
    if kind.starts_with("application/vnd.google-apps.") && kind != FOLDER {
        return None;
    }
    Some(Item {
        id: text("id")?,
        name: text("name")?,
        parent: value["parents"][0].as_str().map(str::to_string),
        folder: kind == FOLDER,
        hash: text("sha256Checksum"),
        created: text("createdTime").unwrap_or_default(),
    })
}

/// The paths of a listing relative to the folder `root`: files and folders. Entries outside
/// the folder are dropped. Of folders that share a path the earliest one is used.
pub fn paths<'a>(
    root: &str,
    items: &'a [Item],
) -> (Vec<(String, &'a Item)>, BTreeMap<String, String>) {
    let by_id: BTreeMap<&str, &Item> = items.iter().map(|item| (item.id.as_str(), item)).collect();
    let path_of = |item: &Item| {
        let mut parts = vec![item.name.as_str()];
        let mut parent = item.parent.as_deref();
        for _ in 0..64 {
            match parent {
                Some(id) if id == root => {
                    parts.reverse();
                    return Some(parts.join("/"));
                }
                Some(id) => {
                    let folder = by_id.get(id).filter(|folder| folder.folder)?;
                    parts.push(&folder.name);
                    parent = folder.parent.as_deref();
                }
                None => return None,
            }
        }
        None
    };
    let mut files = Vec::new();
    let mut folders: BTreeMap<String, &Item> = BTreeMap::new();
    for item in items {
        let Some(path) = path_of(item) else { continue };
        if item.folder {
            let known = folders.entry(path).or_insert(item);
            if (&item.created, &item.id) < (&known.created, &known.id) {
                *known = item;
            }
        } else {
            files.push((path, item));
        }
    }
    let folders = folders
        .into_iter()
        .map(|(path, item)| (path, item.id.clone()))
        .collect();
    (files, folders)
}

/// True when the path is inside a folder the Google Drive desktop app synchronizes. A store
/// folder there would be synchronized twice, by that app and by Tooktak (FR-054).
pub fn in_drive_app_folder(path: &std::path::Path) -> bool {
    let text = path.to_string_lossy();
    text.contains("/Library/CloudStorage/GoogleDrive-")
        || path.components().any(|part| {
            let name = part.as_os_str().to_string_lossy();
            name == "Google Drive" || name == "GoogleDrive" || name == "Google 드라이브"
        })
}

pub struct Drive {
    agent: ureq::Agent,
    token: String,
    root: String,
    /// Folder paths relative to the root, with their IDs.
    folders: BTreeMap<String, String>,
}

/// A request to send, built again for every attempt.
enum Body<'a> {
    None,
    Json(Value),
    Bytes(&'a [u8], &'a str),
}

impl Drive {
    /// `token` is an access token; `root` is the ID of the Tooktak folder, or empty before
    /// the folder is known.
    pub fn new(token: String, root: &str) -> Drive {
        Drive {
            agent: agent(),
            token,
            root: root.to_string(),
            folders: BTreeMap::new(),
        }
    }

    fn send(
        &self,
        method: &str,
        url: &str,
        query: &[(&str, &str)],
        body: Body<'_>,
    ) -> Result<ureq::http::Response<ureq::Body>, SyncError> {
        let bearer = format!("Bearer {}", self.token);
        let mut attempt = 0;
        loop {
            attempt += 1;
            let result = match (&body, method) {
                (Body::None, "GET") => self
                    .agent
                    .get(url)
                    .header("Authorization", &bearer)
                    .query_pairs(query.iter().copied())
                    .call(),
                (Body::None, _) => self
                    .agent
                    .post(url)
                    .header("Authorization", &bearer)
                    .query_pairs(query.iter().copied())
                    .send_empty(),
                (Body::Json(value), "PATCH") => self
                    .agent
                    .patch(url)
                    .header("Authorization", &bearer)
                    .query_pairs(query.iter().copied())
                    .send_json(value),
                (Body::Json(value), _) => self
                    .agent
                    .post(url)
                    .header("Authorization", &bearer)
                    .query_pairs(query.iter().copied())
                    .send_json(value),
                (Body::Bytes(bytes, kind), "PATCH") => self
                    .agent
                    .patch(url)
                    .header("Authorization", &bearer)
                    .header("Content-Type", *kind)
                    .query_pairs(query.iter().copied())
                    .send(*bytes),
                (Body::Bytes(bytes, kind), "PUT") => self
                    .agent
                    .put(url)
                    .header("Authorization", &bearer)
                    .header("Content-Type", *kind)
                    .query_pairs(query.iter().copied())
                    .send(*bytes),
                (Body::Bytes(bytes, kind), _) => self
                    .agent
                    .post(url)
                    .header("Authorization", &bearer)
                    .header("Content-Type", *kind)
                    .query_pairs(query.iter().copied())
                    .send(*bytes),
            };
            let mut response = result.map_err(offline)?;
            let status = response.status().as_u16();
            if status == 403 {
                // Google answers 403 both for "not allowed" and for "too many requests".
                let body: Value = response.body_mut().read_json().unwrap_or(Value::Null);
                if rate_limited(&body) && attempt < ATTEMPTS {
                    std::thread::sleep(pause(attempt));
                    continue;
                }
                let message = body["error"]["message"]
                    .as_str()
                    .unwrap_or("이유를 알 수 없음");
                return Err(SyncError::Drive(format!("HTTP 403: {message}")));
            }
            let busy = matches!(status, 429 | 500 | 502 | 503 | 504);
            if busy && attempt < ATTEMPTS {
                std::thread::sleep(pause(attempt));
                continue;
            }
            return Ok(response);
        }
    }

    /// Fails for every answer that is not a success, with Google's reason.
    fn checked(
        mut response: ureq::http::Response<ureq::Body>,
    ) -> Result<ureq::http::Response<ureq::Body>, SyncError> {
        let status = response.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(response);
        }
        let body: Value = response.body_mut().read_json().unwrap_or(Value::Null);
        let message = body["error"]["message"]
            .as_str()
            .unwrap_or("이유를 알 수 없음");
        Err(match status {
            401 => SyncError::AuthRequired(message.to_string()),
            _ => SyncError::Drive(format!("HTTP {status}: {message}")),
        })
    }

    fn json(
        &self,
        method: &str,
        url: &str,
        query: &[(&str, &str)],
        body: Body<'_>,
    ) -> Result<Value, SyncError> {
        let mut response = Self::checked(self.send(method, url, query, body)?)?;
        response
            .body_mut()
            .read_json()
            .map_err(|error| SyncError::Drive(format!("응답을 읽을 수 없음: {error}")))
    }

    fn list_items(&self, q: &str) -> Result<Vec<Item>, SyncError> {
        let fields = format!("nextPageToken,files({FILE_FIELDS})");
        let mut items = Vec::new();
        let mut page: Option<String> = None;
        loop {
            let mut query = vec![
                ("q", q),
                ("fields", fields.as_str()),
                ("pageSize", "1000"),
                ("spaces", "drive"),
            ];
            if let Some(token) = &page {
                query.push(("pageToken", token));
            }
            let body = self.json("GET", API, &query, Body::None)?;
            items.extend(
                body["files"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(item),
            );
            page = body["nextPageToken"].as_str().map(str::to_string);
            if page.is_none() {
                return Ok(items);
            }
        }
    }

    fn make_folder(&self, name: &str, parent: Option<&str>) -> Result<String, SyncError> {
        let mut meta = json!({ "name": name, "mimeType": FOLDER });
        if let Some(parent) = parent {
            meta["parents"] = json!([parent]);
        }
        let made = self.json("POST", API, &[("fields", "id")], Body::Json(meta))?;
        made["id"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| SyncError::Drive("폴더의 ID를 받지 못함".into()))
    }

    /// Finds the Tooktak folder at the top of the user's Drive, or makes it. Returns the
    /// folder ID and how many folders of that name this app can see.
    pub fn find_or_make_root(&mut self, name: &str) -> Result<(String, usize), SyncError> {
        let escaped = name.replace('\\', "\\\\").replace('\'', "\\'");
        let q = format!(
            "mimeType = '{FOLDER}' and name = '{escaped}' and 'root' in parents and trashed = false"
        );
        let mut found = self.list_items(&q)?;
        found.sort_by(|a, b| (&a.created, &a.id).cmp(&(&b.created, &b.id)));
        let id = match found.first() {
            Some(folder) => folder.id.clone(),
            None => self.make_folder(name, None)?,
        };
        self.root = id.clone();
        Ok((id, found.len().max(1)))
    }

    fn folder_for(&mut self, path: &str) -> Result<String, SyncError> {
        let Some((dir, _)) = path.rsplit_once('/') else {
            return Ok(self.root.clone());
        };
        let mut parent = self.root.clone();
        let mut walked = String::new();
        for part in dir.split('/') {
            if !walked.is_empty() {
                walked.push('/');
            }
            walked.push_str(part);
            parent = match self.folders.get(&walked) {
                Some(id) => id.clone(),
                None => {
                    let id = self.make_folder(part, Some(&parent))?;
                    self.folders.insert(walked.clone(), id.clone());
                    id
                }
            };
        }
        Ok(parent)
    }

    /// Sends `bytes` in two steps: Google hands out an address, the content goes there.
    fn resumable(
        &self,
        method: &str,
        url: &str,
        meta: Value,
        bytes: &[u8],
    ) -> Result<Value, SyncError> {
        let query = [("uploadType", "resumable"), ("fields", FILE_FIELDS)];
        let started = Self::checked(self.send(method, url, &query, Body::Json(meta))?)?;
        let session = started
            .headers()
            .get("location")
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| SyncError::Drive("올릴 주소를 받지 못함".into()))?
            .to_string();
        self.json(
            "PUT",
            &session,
            &[],
            Body::Bytes(bytes, "application/octet-stream"),
        )
    }

    fn fetch(&self, id: &str) -> Result<Vec<u8>, SyncError> {
        let url = format!("{API}/{id}");
        let mut response =
            Self::checked(self.send("GET", &url, &[("alt", "media")], Body::None)?)?;
        response
            .body_mut()
            .with_config()
            .limit(DOWNLOAD_LIMIT)
            .read_to_vec()
            .map_err(offline)
    }

    /// Makes a file in the folder `parent`.
    fn create_in(&self, parent: &str, path: &str, bytes: &[u8]) -> Result<RemoteFile, SyncError> {
        let name = path.rsplit('/').next().unwrap_or(path);
        let meta = json!({ "name": name, "parents": [parent] });
        let made = if bytes.len() > SIMPLE_LIMIT {
            self.resumable("POST", UPLOAD, meta, bytes)?
        } else {
            let boundary = format!("tooktak-{}", &sha256_hex(bytes)[..24]);
            let body = multipart(&meta, bytes, &boundary);
            let kind = format!("multipart/related; boundary={boundary}");
            let query = [("uploadType", "multipart"), ("fields", FILE_FIELDS)];
            self.json("POST", UPLOAD, &query, Body::Bytes(&body, &kind))?
        };
        let id = made["id"]
            .as_str()
            .ok_or_else(|| SyncError::Drive("파일의 ID를 받지 못함".into()))?;
        Ok(RemoteFile {
            path: path.to_string(),
            id: id.to_string(),
            hash: self.hash_of(&made, bytes),
            created: made["createdTime"].as_str().unwrap_or_default().to_string(),
        })
    }

    fn discard(&self, id: &str) -> Result<(), SyncError> {
        let url = format!("{API}/{id}");
        let response = self.send(
            "PATCH",
            &url,
            &[("fields", "id")],
            Body::Json(json!({ "trashed": true })),
        )?;
        // A file that is already gone needs no removal.
        if response.status().as_u16() == 404 {
            return Ok(());
        }
        Self::checked(response).map(|_| ())
    }

    fn hash_of(&self, value: &Value, bytes: &[u8]) -> String {
        value["sha256Checksum"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| sha256_hex(bytes))
    }
}

/// A `multipart/related` body: the file's metadata, then its content.
pub fn multipart(meta: &Value, bytes: &[u8], boundary: &str) -> Vec<u8> {
    let mut body = Vec::with_capacity(bytes.len() + 512);
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n")
            .as_bytes(),
    );
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

impl Remote for Drive {
    fn list(&mut self) -> Result<Vec<RemoteFile>, SyncError> {
        let items = self.list_items("trashed = false")?;
        let (files, folders) = paths(&self.root, &items);
        let mut listed = Vec::new();
        for (path, item) in files {
            let hash = match &item.hash {
                Some(hash) => hash.clone(),
                // No hash from Drive: read the content once to know it.
                None => sha256_hex(&self.fetch(&item.id)?),
            };
            listed.push(RemoteFile {
                path,
                id: item.id.clone(),
                hash,
                created: item.created.clone(),
            });
        }
        self.folders = folders;
        Ok(listed)
    }

    fn stat(&mut self, id: &str) -> Result<Option<String>, SyncError> {
        let url = format!("{API}/{id}");
        let response = self.send(
            "GET",
            &url,
            &[("fields", "sha256Checksum,trashed")],
            Body::None,
        )?;
        if response.status().as_u16() == 404 {
            return Ok(None);
        }
        let body: Value = Self::checked(response)?
            .body_mut()
            .read_json()
            .unwrap_or(Value::Null);
        if body["trashed"].as_bool() == Some(true) {
            return Ok(None);
        }
        match body["sha256Checksum"].as_str() {
            Some(hash) => Ok(Some(hash.to_string())),
            None => Ok(Some(sha256_hex(&self.fetch(id)?))),
        }
    }

    fn download(&mut self, id: &str) -> Result<Vec<u8>, SyncError> {
        self.fetch(id)
    }

    fn create(&mut self, path: &str, bytes: &[u8]) -> Result<RemoteFile, SyncError> {
        let parent = self.folder_for(path)?;
        self.create_in(&parent, path, bytes)
    }

    fn create_many(&mut self, files: &[(String, Vec<u8>)]) -> Vec<Result<RemoteFile, SyncError>> {
        // Folders are made one at a time first: two requests for the same new folder
        // would make it twice.
        let mut results: Vec<Option<Result<RemoteFile, SyncError>>> = Vec::new();
        let mut jobs: Vec<(usize, String)> = Vec::new();
        for (index, (path, _)) in files.iter().enumerate() {
            match self.folder_for(path) {
                Ok(parent) => {
                    jobs.push((index, parent));
                    results.push(None);
                }
                Err(error) => results.push(Some(Err(error))),
            }
        }
        let this = &*self;
        let sent = parallel(&jobs, |(index, parent)| {
            let (path, bytes) = &files[*index];
            this.create_in(parent, path, bytes)
        });
        for ((index, _), result) in jobs.iter().zip(sent) {
            results[*index] = Some(result);
        }
        results
            .into_iter()
            .map(|result| {
                result.unwrap_or_else(|| Err(SyncError::Drive("올린 결과를 받지 못함".into())))
            })
            .collect()
    }

    fn download_many(&mut self, ids: &[String]) -> Vec<Result<Vec<u8>, SyncError>> {
        let this = &*self;
        parallel(ids, |id| this.fetch(id))
    }

    fn trash_many(&mut self, ids: &[String]) -> Vec<Result<(), SyncError>> {
        let this = &*self;
        parallel(ids, |id| this.discard(id))
    }

    fn update(&mut self, id: &str, bytes: &[u8]) -> Result<String, SyncError> {
        let url = format!("{UPLOAD}/{id}");
        let made = if bytes.len() > SIMPLE_LIMIT {
            self.resumable("PATCH", &url, json!({}), bytes)?
        } else {
            let query = [("uploadType", "media"), ("fields", FILE_FIELDS)];
            self.json(
                "PATCH",
                &url,
                &query,
                Body::Bytes(bytes, "application/octet-stream"),
            )?
        };
        Ok(self.hash_of(&made, bytes))
    }

    fn trash(&mut self, id: &str) -> Result<(), SyncError> {
        self.discard(id)
    }
}

#[cfg(test)]
#[path = "drive_tests.rs"]
mod tests;
