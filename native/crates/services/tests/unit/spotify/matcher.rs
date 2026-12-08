use super::*;

fn sc(title: &str, artist: &str, dur: u64) -> Track {
    serde_json::from_value(serde_json::json!({"id": 1, "source": "soundcloud", "title": title, "artist": artist, "duration": dur})).unwrap()
}

fn sp(title: &str, artist: &str, dur: u64) -> RemoteTrack {
    RemoteTrack {
        title: title.into(),
        artist: artist.into(),
        duration: dur,
    }
}

#[test]
fn strip_noise_removes_brackets_and_release_suffixes() {
    assert_eq!(strip_noise("Song (feat. X) [Live]"), "Song");
    assert_eq!(strip_noise("Song - 2011 Remaster"), "Song - 2011 Remaster");
    assert_eq!(strip_noise("Song - Remastered 2011"), "Song");
    assert_eq!(strip_noise("  A   B "), "A B");
}

#[test]
fn exact_match_scores_high_and_variants_are_penalised() {
    let spotify = sp("Midnight City", "M83", 243_000);
    let exact = score_candidate(&spotify, &sc("M83 - Midnight City", "M83", 243_500));
    assert!(exact > 0.9, "{exact}");
    let remix = score_candidate(
        &spotify,
        &sc("Midnight City (Eric Prydz Remix)", "M83", 243_500),
    );
    assert!(exact - remix > 0.3);
    let other = score_candidate(&spotify, &sc("Completely different", "Someone", 100_000));
    assert!(other < 0.2);
}

#[test]
fn duration_buckets() {
    let t = sc("Song", "Artist", 100_000);
    let near = score_candidate(&sp("Song", "Artist", 102_000), &t);
    let mid = score_candidate(&sp("Song", "Artist", 108_000), &t);
    let far = score_candidate(&sp("Song", "Artist", 160_000), &t);
    assert!(near > mid && mid > far);
    let unknown = score_candidate(&sp("Song", "Artist", 0), &t);
    assert!((unknown - (0.5 + 0.3 + 0.2 * 0.5)).abs() < 1e-9);
}
