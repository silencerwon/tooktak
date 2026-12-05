use super::*;
use crate::model::{Due, Status, parse_timestamp};
use chrono::NaiveDate;

const EXAMPLE: &str = "---\ntooktak: 1\nid: 2\ntitle: 치과 예약\nstatus: todo\norder: 1\ndue: 2026-12-10\ncreated: 2026-12-05T10:00:00+09:00\nupdated: 2026-12-05T10:30:00+09:00\nlinks:\n  - https://example.com/reservation\nattachments:\n  - attachments/0002/capture.png\nsource_text: attachments/0002/source.txt\n---\n스케일링 예약. 오전 시간으로 요청할 것.\n";

fn example_task() -> Task {
    parse(EXAMPLE).unwrap().into_task().unwrap()
}

#[test]
fn parses_contract_example() {
    let task = example_task();
    assert_eq!(task.id, 2);
    assert_eq!(task.format_version, 1);
    assert_eq!(task.title, "치과 예약");
    assert_eq!(task.status, Status::Todo);
    assert_eq!(task.order, Some(1));
    assert_eq!(
        task.due,
        Some(Due::Date(NaiveDate::from_ymd_opt(2026, 12, 10).unwrap()))
    );
    assert_eq!(
        task.created,
        parse_timestamp("2026-12-05T10:00:00+09:00").unwrap()
    );
    assert_eq!(
        task.updated,
        parse_timestamp("2026-12-05T10:30:00+09:00").unwrap()
    );
    assert_eq!(task.completed, None);
    assert_eq!(task.links, vec!["https://example.com/reservation"]);
    assert_eq!(task.attachments, vec!["attachments/0002/capture.png"]);
    assert_eq!(
        task.source_text.as_deref(),
        Some("attachments/0002/source.txt")
    );
    assert_eq!(task.detail, "스케일링 예약. 오전 시간으로 요청할 것.\n");
    assert!(task.extra.is_empty());
}

#[test]
fn serialized_output_round_trips_to_the_same_bytes() {
    let first = serialize(&example_task());
    let reparsed = parse(&first).unwrap().into_task().unwrap();
    assert_eq!(reparsed, example_task());
    assert_eq!(serialize(&reparsed), first);
}

#[test]
fn writes_known_keys_in_fixed_order_then_unknown_keys() {
    let text = "---\nzeta: 1\ntitle: 순서 확인\nid: 7\nalpha: [a, b]\ncreated: 2026-12-05T10:00:00+09:00\nupdated: 2026-12-05T10:00:00+09:00\n---\n";
    let out = serialize(&parse(text).unwrap().into_task().unwrap());
    let keys: Vec<&str> = out
        .lines()
        .skip(1)
        .take_while(|line| *line != "---")
        .filter(|line| !line.starts_with([' ', '-']))
        .map(|line| line.split(':').next().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "tooktak", "id", "title", "status", "created", "updated", "zeta", "alpha"
        ]
    );
}

#[test]
fn omits_optional_keys_without_a_value() {
    let text = "---\nid: 1\ntitle: 최소\nstatus: done\ncreated: 2026-12-05T10:00:00+09:00\nupdated: 2026-12-05T10:00:00+09:00\n---\n";
    let out = serialize(&parse(text).unwrap().into_task().unwrap());
    for key in [
        "order:",
        "due:",
        "completed:",
        "links:",
        "attachments:",
        "source_text:",
    ] {
        assert!(!out.contains(key), "unexpected key {key} in {out}");
    }
}

#[test]
fn reads_crlf_front_matter() {
    let text = EXAMPLE.replace('\n', "\r\n");
    let task = parse(&text).unwrap().into_task().unwrap();
    assert_eq!(task.title, "치과 예약");
    assert_eq!(task.detail, "스케일링 예약. 오전 시간으로 요청할 것.\r\n");
}

#[test]
fn preserves_body_bytes() {
    let body = "  앞 공백과 줄 끝 공백  \n\n---\n# 제목처럼 보이는 줄\n\t탭\n마지막 줄바꿈 없음";
    let text = format!(
        "---\nid: 1\ntitle: 본문\ncreated: 2026-12-05T10:00:00+09:00\nupdated: 2026-12-05T10:00:00+09:00\n---\n{body}"
    );
    let task = parse(&text).unwrap().into_task().unwrap();
    assert_eq!(task.detail, body);
    assert!(serialize(&task).ends_with(&format!("---\n{body}")));
}

#[test]
fn reads_title_only_file_with_defaults() {
    let parsed = parse("---\ntitle: 제목만\n---\n").unwrap();
    assert_eq!(parsed.id, None);
    assert_eq!(parsed.version, None);
    assert_eq!(parsed.created, None);
    assert_eq!(parsed.status, Status::Todo);
    assert_eq!(parsed.order, None);
    assert_eq!(parsed.due, None);
    assert!(parsed.links.is_empty());
    assert_eq!(parsed.detail, "");
    assert!(parsed.into_task().is_err());
}

#[test]
fn reads_date_time_due_and_completed() {
    let text = "---\nid: 3\ntitle: 시각\nstatus: done\ndue: 2026-12-10T18:00:00+09:00\ncreated: 2026-12-05T10:00:00+09:00\nupdated: 2026-12-06T10:00:00+09:00\ncompleted: 2026-12-06T10:00:00+09:00\n---\n";
    let task = parse(text).unwrap().into_task().unwrap();
    assert_eq!(
        task.due,
        Some(Due::DateTime(
            parse_timestamp("2026-12-10T18:00:00+09:00").unwrap()
        ))
    );
    assert_eq!(task.completed, parse_timestamp("2026-12-06T10:00:00+09:00"));
    assert_eq!(parse(&serialize(&task)).unwrap().into_task().unwrap(), task);
}

#[test]
fn keeps_titles_that_need_quoting() {
    let text = "---\nid: 1\ntitle: \"확인: 예/아니오 #1 'x'\"\ncreated: 2026-12-05T10:00:00+09:00\nupdated: 2026-12-05T10:00:00+09:00\n---\n";
    let task = parse(text).unwrap().into_task().unwrap();
    assert_eq!(task.title, "확인: 예/아니오 #1 'x'");
    assert_eq!(
        parse(&serialize(&task)).unwrap().into_task().unwrap().title,
        task.title
    );
}

#[test]
fn rejects_unreadable_files() {
    let cases = [
        ("not a task", "first line"),
        ("---\ntitle: 닫히지 않음\n", "unclosed"),
        ("---\ntitle: [깨진 yaml\n---\n", "yaml syntax"),
        ("---\nid: 1\n---\n", "missing title"),
        ("---\ntitle: ''\n---\n", "empty title"),
        ("---\ntitle: 상태\nstatus: later\n---\n", "bad status"),
        ("---\ntitle: 순서\norder: 0\n---\n", "bad order"),
        ("---\ntitle: 마감\ndue: someday\n---\n", "bad due"),
        ("---\ntitle: 번호\nid: abc\n---\n", "bad id"),
        ("---\n- title\n---\n", "not a mapping"),
    ];
    for (text, label) in cases {
        assert!(parse(text).is_err(), "{label} should be unreadable");
    }
    let long = format!("---\ntitle: {}\n---\n", "가".repeat(201));
    assert!(parse(&long).is_err());
}

#[test]
fn rejects_paths_outside_the_store() {
    for path in ["../secret.png", "/etc/passwd", "attachments/../../x"] {
        let text = format!("---\ntitle: 경로\nattachments:\n  - {path}\n---\n");
        assert!(parse(&text).is_err(), "{path} should be rejected");
    }
}
