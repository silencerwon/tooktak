//! Signing in to Google from a command-line program. See `research.md` R3 of feature 004:
//! the authorization-code flow with PKCE, returning to a port on 127.0.0.1.
//!
//! The access token stays in memory. The refresh token goes to the keychain (`secrets.rs`).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

use crate::SyncError;
use crate::secrets::Client;

/// The only permission Tooktak asks for: files the app itself made.
pub const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const WAIT: Duration = Duration::from_secs(300);

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into()
}

/// A transport failure: the request never got an answer.
pub fn offline(error: ureq::Error) -> SyncError {
    SyncError::Offline(error.to_string())
}

fn random(bytes: usize) -> Result<String, SyncError> {
    let mut buffer = vec![0u8; bytes];
    getrandom::fill(&mut buffer)
        .map_err(|error| SyncError::Drive(format!("난수를 만들 수 없음: {error}")))?;
    Ok(URL_SAFE_NO_PAD.encode(buffer))
}

/// The PKCE challenge of a verifier (S256).
pub fn challenge_of(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok());
        match (
            bytes[index],
            hex.and_then(|pair| u8::from_str_radix(pair, 16).ok()),
        ) {
            (b'%', Some(byte)) => {
                out.push(byte);
                index += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                index += 1;
            }
            (byte, _) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The address of Google's consent screen.
pub fn auth_url(client_id: &str, redirect: &str, challenge: &str, state: &str) -> String {
    let pairs = [
        ("client_id", client_id),
        ("redirect_uri", redirect),
        ("response_type", "code"),
        ("scope", SCOPE),
        ("code_challenge", challenge),
        ("code_challenge_method", "S256"),
        ("state", state),
        ("access_type", "offline"),
        ("prompt", "consent"),
    ];
    let query: Vec<String> = pairs
        .iter()
        .map(|(key, value)| format!("{key}={}", encode(value)))
        .collect();
    format!("{AUTH_URL}?{}", query.join("&"))
}

/// The value of a query parameter in a request target such as `/?code=abc&state=x`.
pub fn query_value(target: &str, key: &str) -> Option<String> {
    let query = target.split_once('?')?.1;
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(name, _)| *name == key)
        .map(|(_, value)| decode(value))
}

fn respond(stream: &mut TcpStream, status: &str, headers: &str, body: &str) {
    let page =
        format!("<!doctype html><meta charset=\"utf-8\"><title>Tooktak</title><p>{body}</p>");
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{headers}Content-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}

fn request_target(stream: &TcpStream) -> Option<String> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    line.split_whitespace().nth(1).map(str::to_string)
}

/// Opens a port, tells the caller the local address to open, and waits for Google to send
/// the user back with a code. The local address redirects to Google, so the client ID is
/// in no command argument.
fn wait_for_code(
    client: &Client,
    verifier: &str,
    announce: &mut dyn FnMut(&str),
) -> Result<(String, String), SyncError> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let redirect = format!("http://127.0.0.1:{}", listener.local_addr()?.port());
    let state = random(16)?;
    let consent = auth_url(&client.id, &redirect, &challenge_of(verifier), &state);
    announce(&format!("{redirect}/start"));

    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        let Ok((mut stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let _ = stream.set_nonblocking(false);
        let Some(target) = request_target(&stream) else {
            continue;
        };
        if target.starts_with("/start") {
            respond(
                &mut stream,
                "302 Found",
                &format!("Location: {consent}\r\n"),
                "Google 로그인 화면으로 이동함",
            );
        } else if let Some(reason) = query_value(&target, "error") {
            respond(
                &mut stream,
                "200 OK",
                "",
                "로그인을 마치지 못함. 터미널을 확인함",
            );
            return Err(SyncError::AuthRequired(format!(
                "Google이 로그인을 거절함 ({reason})"
            )));
        } else if let Some(code) = query_value(&target, "code") {
            if query_value(&target, "state").as_deref() != Some(state.as_str()) {
                respond(&mut stream, "400 Bad Request", "", "요청이 맞지 않음");
                continue;
            }
            respond(
                &mut stream,
                "200 OK",
                "",
                "Tooktak을 연결함. 이 창을 닫아도 됨",
            );
            return Ok((code, redirect));
        } else {
            respond(&mut stream, "404 Not Found", "", "없는 주소");
        }
    }
    Err(SyncError::AuthRequired(
        "5분 안에 로그인을 마치지 않음".into(),
    ))
}

fn token_request(form: &[(&str, &str)]) -> Result<(u16, serde_json::Value), SyncError> {
    let mut response = agent()
        .post(TOKEN_URL)
        .send_form(form.iter().copied())
        .map_err(offline)?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .read_json()
        .unwrap_or(serde_json::Value::Null);
    Ok((status, body))
}

fn reason(body: &serde_json::Value) -> String {
    let field = |name: &str| body[name].as_str().unwrap_or("").to_string();
    match (field("error"), field("error_description")) {
        (error, description) if !description.is_empty() => format!("{error}: {description}"),
        (error, _) if !error.is_empty() => error,
        _ => "알 수 없는 응답".into(),
    }
}

/// Signs the user in through their browser and returns the refresh token.
pub fn authorize(client: &Client, announce: &mut dyn FnMut(&str)) -> Result<String, SyncError> {
    let verifier = random(48)?;
    let (code, redirect) = wait_for_code(client, &verifier, announce)?;
    let (status, body) = token_request(&[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("client_id", &client.id),
        ("client_secret", &client.secret),
        ("redirect_uri", &redirect),
        ("code_verifier", &verifier),
    ])?;
    if status != 200 {
        return Err(SyncError::AuthRequired(reason(&body)));
    }
    body["refresh_token"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| SyncError::AuthRequired("Google이 refresh token을 주지 않음".into()))
}

/// Trades the refresh token for an access token. An expired or revoked refresh token is
/// `AuthRequired`: the user connects again.
pub fn access_token(client: &Client, refresh: &str) -> Result<String, SyncError> {
    let (status, body) = token_request(&[
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh),
        ("client_id", &client.id),
        ("client_secret", &client.secret),
    ])?;
    match (status, body["access_token"].as_str()) {
        (200, Some(token)) => Ok(token.to_string()),
        (400 | 401, _) => Err(SyncError::AuthRequired(reason(&body))),
        _ => Err(SyncError::Drive(format!(
            "토큰 요청 실패 (HTTP {status}): {}",
            reason(&body)
        ))),
    }
}

#[cfg(test)]
#[path = "oauth_tests.rs"]
mod tests;
