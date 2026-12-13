//! Filling the form from a shared text. See `contracts/mobile-api.md` "폼 채우기".
//!
//! These functions read no store and use no network: the instruction and the reading of
//! the reply are the core's, the model runs in Kotlin.

use chrono::NaiveDate;
use tooktak_core::dates::{self, Resolved};
use tooktak_core::extract;

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Draft {
    pub title: String,
    pub detail: String,
    /// The date expression as the model found it.
    pub date_text: String,
    /// `YYYY-MM-DD` or `YYYY-MM-DD HH:MM`.
    pub due: Option<String>,
}

/// `today` is the device's date, `YYYY-MM-DD`. A date that cannot be read is no date at all.
fn date(today: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(today.trim(), "%Y-%m-%d").ok()
}

#[uniffi::export]
pub fn fill_prompt(text: String, has_image: bool, today: String) -> String {
    date(&today).map_or_else(String::new, |today| {
        extract::prompt(&text, has_image, today)
    })
}

#[uniffi::export]
pub fn fill_parse(reply: String, today: String) -> Option<Draft> {
    let draft = extract::parse(&reply, date(&today)?)?;
    Some(Draft {
        title: draft.title,
        detail: draft.detail,
        date_text: draft.date_text,
        due: draft.due.map(Resolved::to_input),
    })
}

#[uniffi::export]
pub fn resolve_date(expression: String, today: String) -> Option<String> {
    dates::resolve(&expression, date(&today)?).map(Resolved::to_input)
}
