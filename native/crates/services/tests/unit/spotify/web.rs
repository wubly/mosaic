use super::*;

#[test]
fn page_errors_become_player_bar_messages() {
    assert_eq!(error_message("account", "x"), NEEDS_PREMIUM);
    assert_eq!(error_message("auth", "x"), NOT_STREAMING);
    assert!(error_message("init", "no EME").contains("no EME"));
    assert!(error_message("playback", "boom").contains("boom"));
}

#[test]
fn a_queue_that_only_repeats_the_playing_track_is_empty() {
    let t = |id: &str| json!({ "id": id, "uri": format!("spotify:track:{id}"), "name": id });
    let echo = json!([t("a"), t("a"), t("a")]);
    assert!(up_next(Some("spotify:track:a"), &echo).is_empty());
    let list = json!([t("a"), t("b"), t("b"), t("c")]);
    let ids: Vec<_> = up_next(Some("spotify:track:a"), &list)
        .into_iter()
        .map(|t| t.id.key())
        .collect();
    assert_eq!(ids, ["sp:b", "sp:c"]);
}
