use super::*;
use crate::model::parse_timestamp;
use chrono::NaiveDate;

fn now() -> Timestamp {
    parse_timestamp("2026-12-05T10:00:00+09:00").unwrap()
}

#[test]
fn title_is_trimmed_and_length_checked() {
    assert_eq!(title("  관리비 납부 ").unwrap(), "관리비 납부");
    assert!(matches!(title(""), Err(Error::EmptyTitle)));
    assert!(matches!(title("   "), Err(Error::EmptyTitle)));
    assert!(title(&"가".repeat(200)).is_ok());
    assert!(matches!(title(&"가".repeat(201)), Err(Error::TitleTooLong)));
}

#[test]
fn order_must_be_positive() {
    assert_eq!(order(1).unwrap(), 1);
    assert!(matches!(order(0), Err(Error::InvalidOrder)));
}

#[test]
fn status_accepts_file_values_and_korean_names() {
    assert_eq!(status("done").unwrap(), Status::Done);
    assert_eq!(status("진행 중").unwrap(), Status::Doing);
    assert!(matches!(status("later"), Err(Error::InvalidStatus(_))));
}

#[test]
fn due_accepts_documented_formats() {
    let date = |d| Due::Date(NaiveDate::from_ymd_opt(2026, 12, d).unwrap());
    assert_eq!(due("2026-12-10", now()).unwrap(), date(10));
    assert_eq!(due("today", now()).unwrap(), date(5));
    assert_eq!(due("tomorrow", now()).unwrap(), date(6));
    let at = Due::DateTime(parse_timestamp("2026-12-10T18:00:00+09:00").unwrap());
    assert_eq!(due("2026-12-10 18:00", now()).unwrap(), at);
    assert_eq!(due("2026-12-10T18:00", now()).unwrap(), at);
    assert_eq!(due("2026-12-10T18:00:00+09:00", now()).unwrap(), at);
    assert_eq!(
        due("2026-12-10T09:00:00Z", now()).unwrap(),
        Due::DateTime(parse_timestamp("2026-12-10T09:00:00Z").unwrap())
    );
}

#[test]
fn due_rejects_unknown_formats() {
    for raw in ["", "someday", "2026-13-01", "12/10", "2026-12-10 25:00"] {
        assert!(
            matches!(due(raw, now()), Err(Error::InvalidDue(_))),
            "{raw}"
        );
    }
}

#[test]
fn due_filter_accepts_three_values() {
    assert_eq!(due_filter("today").unwrap(), DueFilter::Today);
    assert_eq!(due_filter("week").unwrap(), DueFilter::Week);
    assert_eq!(due_filter("overdue").unwrap(), DueFilter::Overdue);
    assert!(matches!(due_filter("month"), Err(Error::InvalidDue(_))));
}
