use super::*;

fn day(raw: &str) -> NaiveDate {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").unwrap()
}

fn resolved(expression: &str, today: &str) -> Option<String> {
    resolve(expression, day(today)).map(Resolved::to_input)
}

/// Every line of the table in `contracts/extract.md`. Today is Tuesday 2026-12-08.
#[test]
fn the_expressions_of_the_contract() {
    let table = [
        ("12월 15일까지", Some("2026-12-15")),
        ("1월 3일", Some("2027-01-03")),
        (
            "2026년 12월 22일(화) 오후 2시 30분",
            Some("2026-12-22 14:30"),
        ),
        ("12/10(목)", Some("2026-12-10")),
        ("2026-12-15", Some("2026-12-15")),
        ("2026.12.15", Some("2026-12-15")),
        ("오늘", Some("2026-12-08")),
        ("내일까지", Some("2026-12-09")),
        ("모레 오전 9시", Some("2026-12-10 09:00")),
        ("내일모레까지", Some("2026-12-10")),
        ("내일 모레 오후 2시", Some("2026-12-10 14:00")),
        ("토요일 저녁 6시", Some("2026-12-12 18:00")),
        ("이번 주 토요일", Some("2026-12-12")),
        ("다음 주 월요일", Some("2026-12-14")),
        ("화요일", Some("2026-12-08")),
        ("오후 3시", Some("2026-12-08 15:00")),
        ("2시 반", Some("2026-12-08 14:30")),
        ("오후 2:30", Some("2026-12-08 14:30")),
        ("오전 12:30", Some("2026-12-08 00:30")),
        ("밤 12:00", Some("2026-12-08 23:59")),
        ("D-3: 오후 2시", Some("2026-12-08 14:00")),
        ("14:30", Some("2026-12-08 14:30")),
        ("밤 11시", Some("2026-12-08 23:00")),
        ("다음 달 말", None),
        ("3일 뒤", None),
        ("12일~15일", None),
        ("13월 40일", None),
        ("2월 30일", None),
        ("", None),
        ("관리비 납부", None),
    ];
    for (expression, expected) in table {
        assert_eq!(
            resolved(expression, "2026-12-08").as_deref(),
            expected,
            "{expression}"
        );
    }
}

/// SC-011: twenty relative expressions, on different days of the week.
#[test]
fn relative_expressions_on_different_days() {
    let table = [
        // Monday 2026-12-07
        ("2026-12-07", "오늘 중으로", "2026-12-07"),
        ("2026-12-07", "내일 오전 10시", "2026-12-08 10:00"),
        ("2026-12-07", "이번 주 금요일까지", "2026-12-11"),
        ("2026-12-07", "다음 주 월요일", "2026-12-14"),
        ("2026-12-07", "월요일", "2026-12-07"),
        // Wednesday 2026-12-09
        ("2026-12-09", "모레", "2026-12-11"),
        ("2026-12-09", "글피", "2026-12-12"),
        ("2026-12-09", "화요일", "2026-12-15"),
        ("2026-12-09", "이번주 일요일", "2026-12-13"),
        ("2026-12-09", "다음주 수요일 오후 2시", "2026-12-16 14:00"),
        // Saturday 2026-12-12
        ("2026-12-12", "토요일 저녁 6시", "2026-12-12 18:00"),
        ("2026-12-12", "일요일 아침 8시", "2026-12-13 08:00"),
        ("2026-12-12", "금요일", "2026-12-18"),
        ("2026-12-12", "다음 주 금요일", "2026-12-18"),
        // Sunday 2026-12-13: the week began on Monday the 7th.
        ("2026-12-13", "이번 주 일요일", "2026-12-13"),
        ("2026-12-13", "다음 주 일요일", "2026-12-20"),
        ("2026-12-13", "내일 새벽 5시", "2026-12-14 05:00"),
        // The year turns.
        ("2026-12-30", "내일", "2026-12-31"),
        ("2026-12-30", "모레 오후 1시", "2027-01-01 13:00"),
        ("2026-12-30", "다음 주 화요일", "2027-01-05"),
    ];
    assert_eq!(table.len(), 20);
    for (today, expression, expected) in table {
        assert_eq!(
            resolved(expression, today).as_deref(),
            Some(expected),
            "{expression} on {today}"
        );
    }
}

#[test]
fn a_date_without_a_year_is_the_next_such_date() {
    assert_eq!(
        resolved("12월 8일", "2026-12-08").as_deref(),
        Some("2026-12-08")
    );
    assert_eq!(
        resolved("12월 7일", "2026-12-08").as_deref(),
        Some("2027-12-07")
    );
    assert_eq!(
        resolved("2월 29일", "2026-12-08").as_deref(),
        Some("2028-02-29")
    );
    // A year that is written is kept even when it is past.
    assert_eq!(
        resolved("2025년 3월 1일", "2026-12-08").as_deref(),
        Some("2025-03-01")
    );
}

#[test]
fn words_around_the_date_are_ignored() {
    let table = [
        ("납부기한: 12월 15일(화)까지", "2026-12-15"),
        ("12월 22일 오후 2시 30분에 방문 예정", "2026-12-22 14:30"),
        ("12.10 18시", "2026-12-10 18:00"),
        ("내일 오후 12시", "2026-12-09 12:00"),
        ("내일 오전 12시", "2026-12-09 00:00"),
        ("오늘 밤 12시까지", "2026-12-08 23:59"),
        ("내일 정오", "2026-12-09 12:00"),
        ("금요일 9시 15분", "2026-12-11 09:15"),
    ];
    for (expression, expected) in table {
        assert_eq!(
            resolved(expression, "2026-12-08").as_deref(),
            Some(expected),
            "{expression}"
        );
    }
}

#[test]
fn numbers_that_are_not_dates_or_times() {
    for expression in [
        "2시간 안에",
        "187,430원",
        "3.5%",
        "010-1234-5678",
        "25시",
        "14:75",
    ] {
        assert_eq!(resolved(expression, "2026-12-08"), None, "{expression}");
    }
}

#[test]
fn the_first_date_wins() {
    assert_eq!(
        resolved("12월 15일 또는 12월 20일", "2026-12-08").as_deref(),
        Some("2026-12-15")
    );
}

#[test]
fn the_same_input_gives_the_same_result() {
    let today = day("2026-12-08");
    for expression in ["내일까지", "토요일 저녁 6시", "다음 달 말"] {
        assert_eq!(resolve(expression, today), resolve(expression, today));
    }
}
