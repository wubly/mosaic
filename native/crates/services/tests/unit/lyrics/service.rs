use super::*;

fn rec(
    id: i64,
    track: &str,
    artist: &str,
    duration: f64,
    synced: Option<&str>,
    plain: Option<&str>,
) -> Record {
    Record {
        id: Some(id),
        track_name: Some(track.into()),
        artist_name: Some(artist.into()),
        duration: Some(duration),
        synced_lyrics: synced.map(Into::into),
        plain_lyrics: plain.map(Into::into),
        ..Default::default()
    }
}

#[test]
fn score_prefers_synced_and_close() {
    let plain = rec(1, "t", "a", 200.0, None, Some("x"));
    let synced = rec(2, "t", "a", 200.0, Some("[00:01.00] a"), None);
    let word = rec(
        3,
        "t",
        "a",
        200.0,
        Some("[00:01.00] <00:01.00> a <00:02.00> b"),
        None,
    );
    assert_eq!(score_candidate(&plain, 200), 0.0);
    assert_eq!(score_candidate(&synced, 200), -12.0);
    assert_eq!(score_candidate(&word, 200), -18.0);
    assert_eq!(score_candidate(&plain, 500), 60.0);
    assert_eq!(score_candidate(&plain, 205), 5.0);
}

#[test]
fn plan_builds_queries() {
    let p = plan("Artist - Song (Official Video)", "Uploader", 200_400);
    assert_eq!(p.dur, 200);
    assert_eq!(p.tracks[0], "Song");
    assert_eq!(
        p.exact[0],
        "get?artist_name=Artist&track_name=Song&duration=200"
    );
    assert!(p.exact.len() <= 8);
    assert_eq!(p.fuzzy[0], "search?track_name=Song&artist_name=Artist");
    assert!(p.fuzzy.iter().any(|q| q == "search?track_name=Song"));
    assert!(p.fuzzy.iter().any(|q| q == "search?q=Song+Artist"));
}

#[test]
fn pick_needs_the_same_song_and_artist_with_synced_lyrics() {
    let p = plan("Artist - Song", "Uploader", 200_000);
    let synced = Some("[00:01.00] a");
    // Right length, wrong song: never good enough on its own.
    let close_other = rec(1, "Other", "Nobody", 201.0, synced, None);
    let other_title = rec(2, "Different", "Artist", 200.0, synced, None);
    let other_artist = rec(3, "Song", "Somebody Else", 200.0, synced, None);
    let plain_only = rec(4, "Song", "Artist", 200.0, None, Some("plain"));
    let too_long = rec(5, "Song", "Artist", 230.0, synced, None);
    let near = rec(6, "Song", "Artist", 210.0, synced, None);
    let exact = rec(7, "Song", "Artist", 200.0, synced, None);
    let featuring = rec(
        8,
        "Song (feat. Someone)",
        "Artist, Someone",
        201.0,
        synced,
        None,
    );

    for wrong in [close_other, other_title, other_artist, plain_only, too_long] {
        let id = wrong.id;
        assert_eq!(pick(vec![wrong], &p).and_then(|r| r.id), None, "{id:?}");
    }
    assert_eq!(pick(vec![near.clone()], &p).and_then(|r| r.id), Some(6));
    assert_eq!(pick(vec![near, exact], &p).and_then(|r| r.id), Some(7));
    assert_eq!(pick(vec![featuring], &p).and_then(|r| r.id), Some(8));
}

fn with_words(mut r: Record) -> Record {
    r.has_word_sync = Some(true);
    r.lyricsfile = Some(
        "lines:\n- text: a\n  start_ms: 1500\n  words:\n  - text: a\n    start_ms: 1600\n".into(),
    );
    r
}

#[test]
fn pick_prefers_words_only_at_the_same_length() {
    let p = plan("Artist - Song", "Uploader", 200_000);
    let synced = Some("[00:01.00] a");
    let exact = rec(1, "Song", "Artist", 200.0, synced, None);
    let words = with_words(rec(2, "Song", "Artist", 201.0, synced, None));
    let other_edit = with_words(rec(3, "Song", "Artist", 206.0, synced, None));
    let other_song = with_words(rec(4, "Else", "Artist", 200.0, synced, None));

    let id = |records: &[&Record]| {
        pick(records.iter().map(|r| (*r).clone()).collect(), &p).and_then(|r| r.id)
    };
    assert_eq!(id(&[&exact, &words]), Some(2));
    assert_eq!(id(&[&exact, &other_edit, &other_song]), Some(1));
    assert_eq!(id(&[&other_edit]), Some(3));
    assert_eq!(score_candidate(&words, 201), -18.0);
}

#[test]
fn shaping_uses_the_word_timings() {
    let r = with_words(rec(1, "t", "a", 1.0, Some("[00:01.00] a"), None));
    let l = shape_lyrics(&r, "lrclib");
    assert_eq!((l.synced[0].t, l.meta.kind), (1.5, LyricsKind::Word));

    let broken = Record {
        lyricsfile: Some("lines: [".into()),
        ..r
    };
    let l = shape_lyrics(&broken, "lrclib");
    assert_eq!((l.synced[0].t, l.meta.kind), (1.0, LyricsKind::Synced));
}

#[test]
fn titles_match_whole_not_by_a_short_word_inside() {
    assert!(same_title("song", "song"));
    assert!(same_title("song", "song remastered"));
    assert!(!same_title("love", "i will always love you"));
    assert!(!same_title("", "x"));
    assert_eq!(match_key("Song (feat. Someone) [Remix]"), "song");
    // Marks are stripped on both sides alike (й → и), so this still matches itself.
    assert_eq!(match_key("Главный герой - Я"), "главныи герои я");
    assert_eq!(match_key("Nie mów do mnie"), "nie mow do mnie");
}

#[tokio::test]
async fn sidecar_and_choice_precedence() {
    let dir = tempfile::tempdir().unwrap();
    let lrc = dir.path().join("a.lrc");
    std::fs::write(&lrc, "[00:01.00]hello").unwrap();
    let services = Services::new(
        mosaic_core::storage::Dirs::with_root(dir.path()),
        Default::default(),
    )
    .unwrap();
    let args = LyricsArgs {
        id: TrackId::Str("local:abc".into()),
        title: "t".into(),
        artist: "a".into(),
        duration_ms: 1000,
        lrc_path: Some(lrc.to_string_lossy().into_owned()),
    };
    let lyrics = services.get_lyrics(&args).await;
    assert_eq!(
        (lyrics.meta.origin.as_str(), lyrics.synced.len()),
        ("file", 1)
    );
    assert_eq!(lyrics.meta.title, "a.lrc");

    let chosen = Record {
        id: Some(9),
        synced_lyrics: Some("[00:02.00] x".into()),
        ..Default::default()
    };
    let mut choices = Choices::new();
    choices.insert("local:abc".into(), chosen);
    write_json_atomic(&dir.path().join(LYRICS_CHOICES_FILE), &choices).unwrap();
    let lyrics = services.get_lyrics(&args).await;
    assert_eq!(
        (lyrics.meta.origin.as_str(), lyrics.synced[0].t),
        ("custom", 2.0)
    );
}
