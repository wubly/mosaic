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
fn a_refused_start_seek_is_retried_until_the_position_is_reached() {
    let refused = json!({ "type": "error", "message": "seek failed: seek_to_restricted" });
    let mut t = Tracker::default();
    let gen = t.begin("spotify:track:a", 30_000, target(Arc::default()));
    t.on_event(&playing("spotify:track:a"));
    assert_eq!(t.on_event(&refused), Action::RetrySeek(30_000));
    assert!(!t.may_feed(gen), "still at the start of the track");
    t.on_event(&json!({ "type": "position_sync", "position_ms": 30_000 }));
    assert!(t.may_feed(gen));
    assert_eq!(
        t.on_event(&refused),
        Action::None,
        "a later seek is not ours"
    );
}

#[test]
fn a_start_seek_refused_for_good_leaves_the_feed_following_soloist() {
    let refused = json!({ "type": "error", "message": "seek failed: seek_to_restricted" });
    let mut t = Tracker::default();
    let gen = t.begin("spotify:track:a", 30_000, target(Arc::default()));
    t.on_event(&playing("spotify:track:a"));
    for _ in 0..SEEK_RETRIES {
        assert_eq!(t.on_event(&refused), Action::RetrySeek(30_000));
    }
    assert_eq!(t.on_event(&refused), Action::None);
    assert!(t.may_feed(gen));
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

#[test]
fn every_platform_gets_its_own_build() {
    assert_eq!(
        build_file("windows", "x86_64"),
        Some("soloist_release_windows_x86_64.zip")
    );
    assert_eq!(
        build_file("macos", "aarch64"),
        Some("soloist_release_osx_arm64.tar.gz")
    );
    assert_eq!(build_file("macos", "x86_64"), None, "no Intel Mac build");
    assert_eq!(
        build_file("linux", "x86_64"),
        Some("soloist_release_x86_64.tar.gz")
    );
}

#[test]
fn a_track_still_buffering_after_the_previous_one_has_not_started() {
    let mut t = Tracker::default();
    t.on_event(&playing("spotify:track:old"));
    t.begin("spotify:track:a", 0, target(Arc::default()));
    let next = json!({ "type": "track_changed", "item": { "uri": "spotify:track:a" } });
    assert_eq!(t.on_event(&next), Action::None);
    assert!(
        !t.started,
        "the old track's status says nothing about this one"
    );
    t.on_event(&json!({ "type": "playback_changed", "status": "buffering" }));
    assert!(!t.started);
    t.on_event(&json!({ "type": "playback_changed", "status": "playing" }));
    assert!(t.started);
}

/// Packs `name` (with `body`) into an archive like Spotify's: a zip on Windows, else a tar.gz.
fn archive(dir: &Path, name: &str, body: &str) -> PathBuf {
    let src = dir.join(format!("src-{body}"));
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join(name), body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(src.join(name), mode).unwrap();
    }
    let (file, tar, format) = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap();
        let tar = Path::new(&root).join("System32").join("tar.exe");
        (format!("{body}.zip"), tar, "-acf")
    } else {
        (format!("{body}.tar.gz"), PathBuf::from("tar"), "-czf")
    };
    let out = dir.join(file);
    let status = std::process::Command::new(tar)
        .arg(format)
        .arg(&out)
        .arg("-C")
        .arg(&src)
        .arg(name)
        .status()
        .unwrap();
    assert!(status.success());
    out
}

#[tokio::test]
async fn a_downloaded_build_is_unpacked_and_replaces_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let services = Services::new(
        mosaic_core::storage::Dirs::with_root(dir.path().join("data")),
        Arc::default(),
    )
    .unwrap();
    for body in ["one", "two"] {
        let file = archive(dir.path(), EXE, body);
        let unpacked = dir.path().join(format!("unpacked-{body}"));
        std::fs::create_dir_all(&unpacked).unwrap();
        let exe = services.soloist_place(&file, &unpacked).await.unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), body);
        assert_eq!(
            services.soloist_binary(&SoloistSettings::default()),
            Some(exe),
            "Mosaic's own copy is what runs"
        );
    }

    // An archive without the program leaves the installed one alone.
    let file = archive(dir.path(), "readme", "three");
    let unpacked = dir.path().join("unpacked-three");
    std::fs::create_dir_all(&unpacked).unwrap();
    assert!(services.soloist_place(&file, &unpacked).await.is_err());
    assert!(services.soloist_installed(&SoloistSettings::default()));
}

#[cfg(windows)]
#[test]
fn a_process_is_known_by_its_program_name() {
    let name = process_name(&std::process::id().to_string()).unwrap();
    assert!(name.to_lowercase().ends_with(".exe"), "{name}");
    assert_eq!(process_name("4294967292"), None);
}
