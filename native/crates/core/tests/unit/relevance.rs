use super::*;
use crate::model::TrackId;

fn track(id: u64, title: &str, duration: u64) -> Track {
    serde_json::from_value(serde_json::json!({
        "id": id, "source": "soundcloud", "title": title, "artist": "a", "duration": duration
    }))
    .unwrap()
}

#[test]
fn rejects_talk_unless_seed_is_talk() {
    let seed = track(1, "Song", 200_000);
    assert!(!fits_along(
        &track(2, "My Podcast Ep. 12", 200_000),
        Some(&seed)
    ));
    assert!(!fits_along(
        &track(2, "Full Album stream", 200_000),
        Some(&seed)
    ));
    let talk_seed = track(1, "Podcast 1", 200_000);
    assert!(fits_along(
        &track(2, "Podcast 2", 200_000),
        Some(&talk_seed)
    ));
    assert!(fits_along(&track(2, "Repeat", 200_000), Some(&seed)));
}

#[test]
fn duration_bounds() {
    let seed = track(1, "Song", 200_000);
    assert!(!fits_along(&track(2, "Short", 44_999), Some(&seed)));
    assert!(fits_along(&track(2, "Edge", 45_000), Some(&seed)));
    assert!(!fits_along(&track(2, "Long", 12 * 60_000 + 1), Some(&seed)));
    assert!(fits_along(&track(2, "Unknown length", 0), Some(&seed)));
    let long_seed = track(1, "Set", 20 * 60_000);
    assert!(fits_along(&track(2, "Long", 25 * 60_000), Some(&long_seed)));
    assert!(!fits_along(
        &track(2, "Longer", 31 * 60_000),
        Some(&long_seed)
    ));
}

#[test]
fn same_title_dedupe() {
    let seed = track(1, "Hello, World!", 200_000);
    assert!(!fits_along(&track(2, "hello world", 200_000), Some(&seed)));
    let mut same = track(1, "hello world", 200_000);
    same.id = TrackId::Num(1);
    assert!(fits_along(&same, Some(&seed)));
    assert!(fits_along(&track(2, "hello world", 200_000), None));
}

#[test]
fn non_soundcloud_always_fits() {
    let mut t = track(2, "Podcast", 1);
    t.source = Source::Local;
    assert!(fits_along(&t, None));
}

#[test]
fn clean_collapses_separators() {
    assert_eq!(clean("  Hi -- There!! "), "hi there");
}
