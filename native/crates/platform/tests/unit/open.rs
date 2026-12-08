use super::*;

#[test]
fn only_https_is_allowed() {
    assert!(is_https("https://soundcloud.com/a/b"));
    assert!(!is_https("http://example.com"));
    assert!(!is_https("file:///etc/passwd"));
    assert!(!is_https("javascript:alert(1)"));
    assert!(!open_https("ftp://x"));
}
