//! Unique task identifiers. See `contracts/file-format.md` of feature 004.

use uuid::Uuid;

/// Namespace of identifiers derived from file content.
const NAMESPACE: Uuid = Uuid::from_u128(0x6f0e3a52_1c7b_5d8e_9a40_2b1c3d4e5f60);

/// A new random identifier.
pub fn random() -> String {
    Uuid::new_v4().hyphenated().to_string()
}

/// The identifier of a file that has none. Every device computes the same value from the
/// same file: from the number and the creation time when both are written (`numbered`),
/// otherwise from the title and the body.
pub fn derived(numbered: Option<(u32, String)>, title: &str, detail: &str) -> String {
    let name = match numbered {
        Some((id, created)) => format!("{id}:{created}"),
        None => format!("{title}\n{detail}"),
    };
    Uuid::new_v5(&NAMESPACE, name.as_bytes())
        .hyphenated()
        .to_string()
}

/// Lowercase hyphenated form of a written identifier, or `None` when it is not a UUID.
pub fn normalize(raw: &str) -> Option<String> {
    let raw = raw.trim();
    (raw.len() == 36)
        .then(|| Uuid::try_parse(raw).ok())
        .flatten()
        .map(|uuid| uuid.hyphenated().to_string())
}

/// The first eight characters, used in folder names.
pub fn short(uid: &str) -> &str {
    uid.get(..8).unwrap_or(uid)
}

#[cfg(test)]
#[path = "uid_tests.rs"]
mod tests;
