//! File name generation and Unicode normalization.

use unicode_normalization::UnicodeNormalization;

/// Maximum number of characters taken from the title.
const TITLE_PART_MAX_CHARS: usize = 30;
const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// Normalizes to NFC so that names survive macOS and Google Drive round trips.
pub fn nfc(raw: &str) -> String {
    raw.nfc().collect()
}

/// Builds `<number>-<title part>.md`. The number is zero-padded to four digits.
pub fn file_name(id: u32, title: &str) -> String {
    let cleaned: String = nfc(title)
        .chars()
        .filter(|c| !FORBIDDEN.contains(c) && !c.is_control())
        .collect();
    let joined = cleaned.split_whitespace().collect::<Vec<_>>().join("-");
    let part: String = joined.chars().take(TITLE_PART_MAX_CHARS).collect();
    let part = part.trim_matches('-');
    if part.is_empty() {
        format!("{id:04}.md")
    } else {
        format!("{id:04}-{part}.md")
    }
}

#[cfg(test)]
#[path = "slug_tests.rs"]
mod tests;
