use super::*;

#[test]
fn random_values_are_lowercase_v4_and_differ() {
    let a = random();
    let b = random();
    assert_ne!(a, b);
    assert_eq!(a, a.to_lowercase());
    assert_eq!(a.len(), 36);
    assert_eq!(Uuid::try_parse(&a).unwrap().get_version_num(), 4);
}

#[test]
fn derived_values_depend_only_on_the_input() {
    let numbered = Some((12, "2026-12-05T10:00:00+09:00".to_string()));
    let a = derived(numbered.clone(), "제목", "본문\n");
    assert_eq!(a, derived(numbered.clone(), "다른 제목", "다른 본문"));
    assert_eq!(Uuid::try_parse(&a).unwrap().get_version_num(), 5);

    let other = derived(
        Some((13, "2026-12-05T10:00:00+09:00".to_string())),
        "제목",
        "본문\n",
    );
    assert_ne!(a, other);
}

#[test]
fn files_without_number_or_creation_time_use_title_and_body() {
    let a = derived(None, "제목", "본문\n");
    assert_eq!(a, derived(None, "제목", "본문\n"));
    assert_ne!(a, derived(None, "제목", "다른 본문\n"));
    assert_ne!(a, derived(None, "다른 제목", "본문\n"));
}

#[test]
fn normalize_accepts_only_hyphenated_uuids() {
    assert_eq!(
        normalize(" 3F2B8C1E-7A44-4D0B-9E21-5C6F0A1B2D3E ").as_deref(),
        Some("3f2b8c1e-7a44-4d0b-9e21-5c6f0a1b2d3e")
    );
    assert_eq!(normalize("3f2b8c1e7a444d0b9e215c6f0a1b2d3e"), None);
    assert_eq!(normalize("not-a-uuid"), None);
    assert_eq!(short("3f2b8c1e-7a44-4d0b-9e21-5c6f0a1b2d3e"), "3f2b8c1e");
}
