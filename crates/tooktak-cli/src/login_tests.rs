use super::*;

#[test]
fn the_challenge_is_the_hash_of_the_verifier() {
    // The example of RFC 7636, appendix B.
    assert_eq!(
        challenge_of("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn random_values_are_long_enough_and_differ() {
    let (a, b) = (random(48).unwrap(), random(48).unwrap());
    assert_eq!(a.len(), 64);
    assert_ne!(a, b);
    assert!(
        a.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    );
}

#[test]
fn the_consent_address_asks_for_one_permission_and_offline_access() {
    let url = auth_url("id.apps.example", "http://127.0.0.1:4567", "chal", "st&te");
    assert!(
        url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?client_id=id.apps.example&")
    );
    for part in [
        "redirect_uri=http%3A%2F%2F127.0.0.1%3A4567",
        "response_type=code",
        "scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.file",
        "code_challenge=chal",
        "code_challenge_method=S256",
        "state=st%26te",
        "access_type=offline",
        "prompt=consent",
    ] {
        assert!(url.contains(part), "{part} in {url}");
    }
    assert_eq!(url.matches("scope=").count(), 1);
    assert!(!url.contains("secret"));
}

#[test]
fn values_come_back_from_the_return_address() {
    let target = "/?state=ab%26c&code=4%2F0Ab_x+y&scope=x";
    assert_eq!(query_value(target, "code").as_deref(), Some("4/0Ab_x y"));
    assert_eq!(query_value(target, "state").as_deref(), Some("ab&c"));
    assert_eq!(query_value(target, "error"), None);
    assert_eq!(query_value("/start", "code"), None);
}
