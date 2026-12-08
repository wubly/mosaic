use super::*;

#[test]
fn page_errors_become_player_bar_messages() {
    assert_eq!(error_message("account", "x"), NEEDS_PREMIUM);
    assert_eq!(error_message("auth", "x"), NOT_STREAMING);
    assert!(error_message("init", "no EME").contains("no EME"));
    assert!(error_message("playback", "boom").contains("boom"));
}
