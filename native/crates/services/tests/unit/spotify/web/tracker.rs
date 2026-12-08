use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const A: &str = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
const A_RELINKED: &str = "spotify:track:0yNttAVwMr39qyODHNIkrY";
const B: &str = "spotify:track:3n3Ppam7vgaVa1iaRUc9Lp";

fn target() -> Target {
    Target {
        write: Arc::new(|_| true),
        finish: Arc::new(|| {}),
        fail: Arc::new(|_| {}),
        moved: Arc::new(|_| {}),
    }
}

fn state(uri: &str, linked: Option<&str>, paused: bool, loading: bool, pos: f64) -> PlayerState {
    PlayerState {
        uri: Some(uri.into()),
        linked_from: linked.map(str::to_string),
        paused,
        loading,
        position_ms: pos,
        duration_ms: 213_000.0,
    }
}

#[test]
fn a_relinked_track_starts_and_is_not_mistaken_for_moving_on() {
    let mut t = Tracker::default();
    t.begin(A, 0, target());
    assert_eq!(
        t.on_state(&state(A_RELINKED, Some(A), false, true, 0.0)),
        Action::None
    );
    assert!(!t.started);
    assert_eq!(
        t.on_state(&state(A_RELINKED, Some(A), false, false, 10.0)),
        Action::None
    );
    assert!(t.started && t.playing());
    assert_eq!(
        t.on_state(&state(A_RELINKED, Some(A), false, false, 1000.0)),
        Action::None
    );
}

#[test]
fn paused_at_zero_after_playing_is_the_end_of_the_track() {
    let mut t = Tracker::default();
    t.begin(A, 0, target());
    t.on_state(&state(A, None, false, false, 50.0));
    assert_eq!(
        t.on_state(&state(A, None, true, false, 0.0)),
        Action::Finish
    );
}

#[test]
fn a_pause_from_mosaic_at_zero_is_not_an_end() {
    let mut t = Tracker::default();
    t.begin(A, 0, target());
    t.on_state(&state(A, None, false, false, 5.0));
    t.set_paused_by_us(true);
    assert_eq!(t.on_state(&state(A, None, true, false, 0.0)), Action::None);
    // Resuming clears it, so a later natural end still counts.
    t.on_state(&state(A, None, false, false, 10.0));
    assert_eq!(
        t.on_state(&state(A, None, true, false, 0.0)),
        Action::Finish
    );
}

#[test]
fn a_pause_mid_track_is_not_an_end() {
    let mut t = Tracker::default();
    t.begin(A, 0, target());
    t.on_state(&state(A, None, false, false, 5.0));
    assert_eq!(
        t.on_state(&state(A, None, true, false, 30_000.0)),
        Action::None
    );
}

#[test]
fn another_track_after_ours_means_spotify_moved_on() {
    let mut t = Tracker::default();
    t.begin(A, 0, target());
    t.on_state(&state(A, None, false, false, 5.0));
    assert_eq!(
        t.on_state(&state(B, None, false, false, 0.0)),
        Action::Finish
    );
}

#[test]
fn the_previous_track_still_reported_before_ours_starts_is_ignored() {
    let mut t = Tracker::default();
    t.begin(B, 0, target());
    assert_eq!(
        t.on_state(&state(A, None, false, false, 90_000.0)),
        Action::None
    );
    assert!(!t.started);
    t.on_state(&state(B, None, false, false, 0.0));
    assert!(t.started);
}

#[test]
fn successful_start_clears_an_early_playback_error() {
    let mut t = Tracker::default();
    t.begin(A, 0, target());
    t.note_playback_error("transient".into());
    t.on_state(&state(A, None, false, true, 0.0));
    assert_eq!(t.playback_error.as_deref(), Some("transient"));
    t.on_state(&state(A, None, false, false, 5.0));
    assert!(t.started && t.playing());
    assert!(t.playback_error.is_none());
    t.note_playback_error("late".into());
    assert!(t.playback_error.is_none());
}

#[test]
fn errors_fail_only_a_track_that_has_not_started() {
    let mut t = Tracker::default();
    t.begin(A, 0, target());
    assert_eq!(t.on_error("boom".into()), Action::Fail("boom".into()));
    t.on_state(&state(A, None, false, false, 5.0));
    assert_eq!(t.on_error("late".into()), Action::None);
}

#[test]
fn the_feed_follows_the_live_position_and_never_runs_far_ahead() {
    let mut t = Tracker::default();
    let gen = t.begin(A, 0, target());
    assert!(!t.may_feed(gen), "nothing is fed before the track starts");
    t.on_state(&state(A, None, false, false, 0.0));
    assert!(t.may_feed(gen));
    t.fed = t.position() + LEAD_SECS + 0.1;
    assert!(!t.may_feed(gen));
    assert!(!t.may_feed(gen + 1), "a stale feeder bows out");
}

#[test]
fn a_start_position_and_seeks_move_the_feed() {
    let mut t = Tracker::default();
    t.begin(A, 60_000, target());
    assert!((t.fed - 60.0).abs() < 1e-9);
    t.seek(15_000);
    assert!((t.fed - 15.0).abs() < 1e-9);
    assert!((t.position() - 15.0).abs() < 0.05);
}

#[test]
fn clearing_hands_back_the_target_and_ignores_later_states() {
    let finished = Arc::new(AtomicUsize::new(0));
    let f = Arc::clone(&finished);
    let mut t = Tracker::default();
    t.begin(
        A,
        0,
        Target {
            finish: Arc::new(move || {
                f.fetch_add(1, Ordering::SeqCst);
            }),
            ..target()
        },
    );
    assert!(t.clear().is_some());
    assert_eq!(t.on_state(&state(A, None, true, false, 0.0)), Action::None);
    assert_eq!(finished.load(Ordering::SeqCst), 0);
}

#[test]
fn page_states_parse_with_missing_fields() {
    let st: PlayerState =
        serde_json::from_str(r#"{"uri":"spotify:track:x","paused":true}"#).unwrap();
    assert_eq!(st.uri.as_deref(), Some("spotify:track:x"));
    assert!(st.paused && !st.loading);
    assert_eq!(st.position_ms, 0.0);
}
