use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

/// Upcoming track URIs from a `queue_changed` message, in order.
fn queue_uris(ev: &Value) -> Vec<String> {
    queue_tracks(ev).into_iter().filter_map(|t| t.uri).collect()
}

fn target(finished: Arc<AtomicUsize>) -> Target {
    Target {
        write: Arc::new(|_| true),
        finish: Arc::new(move || {
            finished.fetch_add(1, Ordering::SeqCst);
        }),
        fail: Arc::new(|_| {}),
        moved: Arc::new(|_| {}),
    }
}

fn playing(uri: &str) -> Value {
    json!({ "type": "playback_state", "status": "playing", "item": { "uri": uri },
            "position": { "position_ms": 0, "timestamp_ms": 0, "speed": 1.0 } })
}

#[test]
fn auth_state_drives_pairing() {
    let mut t = Tracker::default();
    t.on_event(&json!({ "type": "auth_state", "logged_in": false, "is_active": false }));
    assert!(!t.logged_in);
    t.on_event(&json!({ "type": "auth_state", "logged_in": true, "is_active": true }));
    assert!(t.logged_in && t.is_active);
}

#[test]
fn a_track_starts_then_finishes_when_soloist_moves_on() {
    let mut t = Tracker::default();
    t.begin("spotify:track:a", 0, target(Arc::default()));
    assert_eq!(t.on_event(&playing("spotify:track:old")), Action::None);
    assert!(!t.started, "the previous track playing doesn't count");
    assert_eq!(t.on_event(&playing("spotify:track:a")), Action::None);
    assert!(t.started);
    let next = json!({ "type": "track_changed", "item": { "uri": "spotify:track:autoplay" } });
    assert_eq!(t.on_event(&next), Action::Finish);
}

#[test]
fn a_move_is_reported_even_while_the_next_track_is_still_buffering() {
    let mut t = Tracker::default();
    t.begin("spotify:track:a", 0, target(Arc::default()));
    t.on_event(&playing("spotify:track:a"));
    let next = json!({ "type": "playback_state", "status": "buffering",
                       "item": { "uri": "spotify:track:b" } });
    assert_eq!(t.on_event(&next), Action::Finish);
    let (_, moved) = t.finish().unwrap();
    assert_eq!(moved.as_deref(), Some("spotify:track:b"));
    assert!(t.follow.is_none());
}

#[test]
fn after_going_idle_the_next_track_soloist_plays_is_followed_once() {
    let mut t = Tracker::default();
    t.begin("spotify:track:a", 0, target(Arc::default()));
    t.on_event(&playing("spotify:track:a"));
    let idle = json!({ "type": "playback_changed", "status": "idle" });
    assert_eq!(t.on_event(&idle), Action::Finish);
    let (_, moved) = t.finish().unwrap();
    assert_eq!(moved, None, "nothing to follow yet");
    assert_eq!(t.on_event(&playing("spotify:track:a")), Action::None);
    assert_eq!(t.on_event(&playing("spotify:track:b")), Action::Follow);
    t.follow = None;
    assert_eq!(t.on_event(&playing("spotify:track:c")), Action::None);
    // A new load from Mosaic drops anything left to follow.
    t.follow = Some(("spotify:track:c".into(), Arc::new(|_| {})));
    t.begin("spotify:track:d", 0, target(Arc::default()));
    assert!(t.follow.is_none());
}

#[test]
fn going_idle_finishes_and_a_start_position_is_applied_once_playing() {
    let mut t = Tracker::default();
    t.begin("spotify:track:a", 30_000, target(Arc::default()));
    assert_eq!(
        t.on_event(&playing("spotify:track:a")),
        Action::Seek(30_000)
    );
    let idle = json!({ "type": "playback_changed", "status": "idle" });
    assert_eq!(t.on_event(&idle), Action::Finish);
}

#[test]
fn pausing_does_not_finish_and_stops_the_feed() {
    let mut t = Tracker::default();
    let gen = t.begin("spotify:track:a", 0, target(Arc::default()));
    t.on_event(&playing("spotify:track:a"));
    assert!(t.may_feed(gen));
    let paused = json!({ "type": "playback_changed", "status": "paused" });
    assert_eq!(t.on_event(&paused), Action::None);
    assert!(!t.may_feed(gen));
}

#[test]
fn the_feed_keeps_going_when_soloist_reports_no_speed_or_resumes() {
    let mut t = Tracker::default();
    let gen = t.begin("spotify:track:a", 0, target(Arc::default()));
    t.on_event(&json!({ "type": "playback_state", "status": "playing",
                        "item": { "uri": "spotify:track:a" } }));
    assert!(t.started);
    t.anchor.at -= Duration::from_secs(2);
    t.fed = 1.0;
    assert!(
        t.may_feed(gen),
        "the clock runs while playing even with no speed reported"
    );

    t.on_event(&json!({ "type": "playback_changed", "status": "paused" }));
    let held = t.position();
    assert!(held >= 2.0 && !t.may_feed(gen));
    t.fed = held;
    t.on_event(&json!({ "type": "playback_changed", "status": "playing" }));
    t.anchor.at -= Duration::from_secs(1);
    assert!(t.may_feed(gen), "resuming starts the clock again");
    assert!(t.position() > held + 0.9);
}

#[test]
fn the_feed_never_runs_far_ahead_of_soloist() {
    let mut t = Tracker::default();
    let gen = t.begin("spotify:track:a", 0, target(Arc::default()));
    t.on_event(&playing("spotify:track:a"));
    t.fed = LEAD_SECS + 0.5;
    assert!(!t.may_feed(gen));
    t.fed = 0.0;
    assert!(t.may_feed(gen));
    assert!(!t.may_feed(gen + 1), "a stale feeder stops");
}

#[test]
fn errors_fail_only_a_track_that_has_not_started() {
    let mut t = Tracker::default();
    t.begin("spotify:track:a", 0, target(Arc::default()));
    let err = json!({ "type": "error", "message": "command requires authentication" });
    assert!(matches!(t.on_event(&err), Action::Fail(m) if m.contains("authentication")));
    t.on_event(&playing("spotify:track:a"));
    assert_eq!(t.on_event(&err), Action::None);
}

#[test]
fn event_and_queue_uris_are_found_wherever_they_sit() {
    assert_eq!(
        event_uri(&json!({ "track": { "uri": "spotify:track:x" } })).as_deref(),
        Some("spotify:track:x")
    );
    assert_eq!(event_uri(&json!({ "item": null })), None);
    assert_eq!(
        event_uri(&json!({ "now": { "song": "spotify:track:y" },
                           "next_tracks": [{ "uri": "spotify:track:z" }] }))
        .as_deref(),
        Some("spotify:track:y")
    );
    let q = json!({ "type": "queue_changed", "next_tracks": [
        { "uri": "spotify:track:1", "name": "a" },
        { "track": { "uri": "spotify:track:2" } },
        { "uri": "spotify:episode:3" }
    ]});
    assert_eq!(queue_uris(&q), ["spotify:track:1", "spotify:track:2"]);
}

#[test]
fn queue_tracks_carry_soloists_metadata() {
    let q = json!({ "type": "queue_changed", "upcoming": [{ "source": "autoplay", "item": {
        "uri": "spotify:track:abc", "entity_type": "track",
        "decorations": {
            "identity": { "name": "Melodyjki" },
            "visual_identity": { "cover": [
                { "url": "s", "size": "small" }, { "url": "d", "size": "default" },
                { "url": "x", "size": "xlarge" } ] },
            "parent": { "entity": { "decorations": { "identity": { "name": "Album" } } } },
            "creators": [
                { "entity": { "decorations": { "identity": { "name": "Borixon" } } } },
                { "entity": { "decorations": { "identity": { "name": "ReTo" } } } } ],
            "playback": { "duration_ms": 144000 } } } }] });
    let t = &queue_tracks(&q)[0];
    assert_eq!(t.id.key(), "sp:abc");
    assert_eq!(t.uri.as_deref(), Some("spotify:track:abc"));
    assert_eq!(
        (t.title.as_str(), t.artist.as_str()),
        ("Melodyjki", "Borixon, ReTo")
    );
    assert_eq!(t.album, "Album");
    assert_eq!((t.artwork.as_str(), t.thumb.as_str()), ("x", "d"));
    assert_eq!(t.duration, 144_000);
}

#[test]
fn queue_is_the_upcoming_list_never_the_history() {
    // The shape Soloist 1.4 sends: history first, then what's next.
    let q = json!({ "type": "queue_changed",
    "previous": [{ "source": "context", "item": { "uri": "spotify:track:old" } }],
    "upcoming": [
        { "source": "autoplay", "item": { "uri": "spotify:track:n1" } },
        { "source": "autoplay", "item": { "uri": "spotify:track:n2" } }
    ]});
    assert_eq!(queue_uris(&q), ["spotify:track:n1", "spotify:track:n2"]);
    let only_history = json!({ "type": "queue_changed",
        "previous": [{ "item": { "uri": "spotify:track:old" } }] });
    assert!(queue_uris(&only_history).is_empty());
}

#[test]
fn a_track_soloist_is_already_playing_is_adopted_not_restarted() {
    let mut t = Tracker::default();
    t.on_event(&playing("spotify:track:b"));
    t.begin("spotify:track:b", 0, target(Arc::default()));
    assert!(t.started);
    t.begin("spotify:track:c", 0, target(Arc::default()));
    assert!(!t.started);
}

#[test]
fn settings_need_a_key_and_a_bad_path_finds_nothing() {
    assert!(!SoloistSettings::default().configured());
    assert!(SoloistSettings {
        api_key: "k".into(),
        ..Default::default()
    }
    .configured());
    assert!(find_binary("/definitely/not/here/soloist").is_none());
}
