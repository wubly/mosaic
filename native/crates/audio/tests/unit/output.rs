use super::*;

#[test]
fn only_a_dead_stream_is_reopened() {
    assert!(!needs_reopen(ErrorKind::Xrun));
    assert!(!needs_reopen(ErrorKind::DeviceChanged));
    assert!(!needs_reopen(ErrorKind::RealtimeDenied));
    assert!(needs_reopen(ErrorKind::DeviceNotAvailable));
    assert!(needs_reopen(ErrorKind::StreamInvalidated));
}
