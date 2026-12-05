use super::*;

#[test]
fn builds_name_from_number_and_title() {
    assert_eq!(file_name(1, "관리비 납부"), "0001-관리비-납부.md");
    assert_eq!(file_name(42, "  치과   예약 "), "0042-치과-예약.md");
}

#[test]
fn removes_characters_that_file_systems_reject() {
    assert_eq!(file_name(1, "a/b\\c:d*e?f\"g<h>i|j"), "0001-abcdefghij.md");
    assert_eq!(file_name(1, "줄\n바꿈\t탭"), "0001-줄바꿈탭.md");
}

#[test]
fn keeps_emoji() {
    assert_eq!(file_name(3, "🎉 파티 준비"), "0003-🎉-파티-준비.md");
}

#[test]
fn limits_title_part_to_30_characters() {
    let name = file_name(1, &"가".repeat(50));
    assert_eq!(name, format!("0001-{}.md", "가".repeat(30)));
}

#[test]
fn falls_back_to_number_when_nothing_remains() {
    assert_eq!(file_name(9, "///"), "0009.md");
    assert_eq!(file_name(9, " - "), "0009.md");
}

#[test]
fn widens_number_beyond_four_digits() {
    assert_eq!(file_name(12345, "x"), "12345-x.md");
}

#[test]
fn normalizes_to_nfc() {
    let nfd = "\u{1112}\u{1161}\u{11ab}"; // 한 in decomposed form
    assert_eq!(nfc(nfd), "한");
    assert_eq!(file_name(1, nfd), "0001-한.md");
}
