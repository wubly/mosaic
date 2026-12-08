use super::*;

fn t(id: u64) -> Track {
    serde_json::from_value(serde_json::json!({
        "id": id, "source": "soundcloud", "title": format!("t{id}"), "artist": "a"
    }))
    .unwrap()
}

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 22).unwrap()
}

#[test]
fn likes_toggle_newest_first() {
    let mut s = Store::default();
    assert!(s.toggle_like(&t(1)));
    assert!(s.toggle_like(&t(2)));
    assert_eq!(s.likes[0].id, TrackId::Num(2));
    assert!(!s.toggle_like(&t(1)));
    assert!(!s.is_liked(&TrackId::Num(1)));
}

#[test]
fn playlist_lifecycle() {
    let mut s = Store::default();
    let id = s.create_playlist("  ", &[t(1)]);
    assert_eq!(id.len(), 8);
    assert!(id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
    assert_eq!(s.playlists[0].name, "Untitled playlist");
    s.rename_playlist(&id, "  Mix ");
    assert_eq!(s.playlists[0].name, "Mix");
    s.rename_playlist(&id, "   ");
    assert_eq!(s.playlists[0].name, "Mix");
    assert!(!s.add_to_playlist(&id, &t(1)));
    assert!(s.add_to_playlist(&id, &t(2)));
    assert!(!s.add_to_playlist("nope", &t(3)));
    s.reorder_playlist(&id, vec![t(2), t(1)]);
    assert_eq!(s.playlists[0].tracks[0].id, TrackId::Num(2));
    s.remove_from_playlist(&id, &TrackId::Num(2));
    assert_eq!(s.playlists[0].tracks.len(), 1);
    s.delete_playlist(&id);
    assert!(s.playlists.is_empty());
}

#[test]
fn strip_drops_lrc_path_for_non_local() {
    let mut track = t(1);
    track.lrc_path = Some("/a.lrc".into());
    let mut s = Store::default();
    s.toggle_like(&track);
    assert!(s.likes[0].lrc_path.is_none());
    track.source = crate::model::Source::Local;
    assert!(track.strip().lrc_path.is_some());
}

#[test]
fn history_dedupes_head_only_and_caps() {
    let mut s = Store::default();
    s.record_play(&t(1), 1);
    s.record_play(&t(1), 2);
    assert_eq!(s.history.len(), 1);
    assert_eq!(s.history[0].at, 2);
    s.record_play(&t(2), 3);
    s.record_play(&t(1), 4);
    assert_eq!(s.history.len(), 3);
    for i in 10..200 {
        s.record_play(&t(i), i as i64);
    }
    assert_eq!(s.history.len(), 100);
    assert_eq!(s.plays["1"].count, 3);
}

#[test]
fn seconds_accumulate_per_track_and_day() {
    let mut s = Store::default();
    s.record_play(&t(1), 1);
    s.add_seconds(&t(1), 15.0, day());
    s.add_seconds(&t(1), 15.0, day());
    s.add_seconds(&t(9), 5.0, day());
    assert_eq!(s.plays["1"].seconds, 30.0);
    assert_eq!(s.plays["1"].count, 1);
    assert_eq!(s.plays["9"].count, 0);
    assert_eq!(s.days["2026-11-22"], 35.0);
    s.clear_history();
    assert!(s.plays.is_empty() && s.days.is_empty() && s.history.is_empty());
}

#[test]
fn sources_dedupe() {
    let mut s = Store::default();
    s.add_sources(&["/a".into(), "/b".into(), "/a".into()]);
    s.add_sources(&["/b".into()]);
    assert_eq!(s.sources, ["/a", "/b"]);
    s.remove_source("/a");
    assert_eq!(s.sources, ["/b"]);
}

#[test]
fn session_patches_merge() {
    let mut s = Store::default();
    s.save_session(Session {
        index: Some(2),
        ..Default::default()
    });
    s.save_session(Session {
        position: Some(4.5),
        ..Default::default()
    });
    let session = s.session.unwrap();
    assert_eq!((session.index, session.position), (Some(2), Some(4.5)));
}
