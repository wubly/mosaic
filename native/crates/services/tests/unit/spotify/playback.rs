use super::*;

#[test]
fn track_uris_parse_and_garbage_does_not() {
    assert!(parse_uri("spotify:track:4uLU6hMCjMI75M1A2tKUQC").is_some());
    assert!(parse_uri("not a uri").is_none());
    assert!(parse_uri("").is_none());
}
