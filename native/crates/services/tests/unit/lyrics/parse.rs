use super::*;

#[test]
fn title_with_artist_prefix() {
    let p = parse_title(
        "Daft Punk & Pharrell - Get Lucky (Official Video) [HD]",
        "Daft Punk Vevo",
    );
    assert_eq!(p.tracks, ["Get Lucky", "Daft Punk & Pharrell - Get Lucky"]);
    assert_eq!(p.artists, ["Daft Punk & Pharrell", "Daft Punk", "Pharrell"]);
}

#[test]
fn title_without_prefix_uses_uploader() {
    let p = parse_title("Blinding Lights ft. Someone", "The Weeknd; Other");
    assert_eq!(p.tracks, ["Blinding Lights"]);
    assert_eq!(p.artists, ["The Weeknd; Other", "The Weeknd", "Other"]);
}

#[test]
fn multiple_dashes_and_junk_tail() {
    let p = parse_title("A - B - C lyrics video", "x");
    assert_eq!(p.tracks, ["B - C", "B", "A - B - C"]);
    assert_eq!(parse_title("", "").tracks, Vec::<String>::new());
}

#[test]
fn x_and_and_split_artists() {
    let p = parse_title("Foo x Bar and Baz - Song", "");
    assert_eq!(p.artists, ["Foo x Bar and Baz", "Foo", "Bar"]);
}

#[test]
fn norm_strips_accents_and_punctuation() {
    assert_eq!(norm("  Beyoncé — Halo!! "), "beyonce halo");
    assert_eq!(norm("ＡＢＣ"), "abc");
}

#[test]
fn lrc_plain_and_multi_stamps() {
    let lines =
        parse_lrc("[ti:x]\n[00:12.50]Hello  world\r\n[01:00.00][00:30.25]Again\n[00:40.00]\nnoise");
    assert_eq!(lines.len(), 3);
    assert_eq!((lines[0].t, lines[0].text.as_str()), (12.5, "Hello world"));
    assert_eq!((lines[1].t, lines[1].text.as_str()), (30.25, "Again"));
    assert_eq!(lines[2].t, 60.0);
    assert!(lines[0].words.is_none());
}

#[test]
fn lrc_word_stamps() {
    let lines = parse_lrc("[00:10.00]<00:10.00> Hello <00:10.50> big <00:11.00>world");
    assert_eq!(lines[0].text, "Hello big world");
    let words = lines[0].words.as_ref().unwrap();
    assert_eq!(
        words.iter().map(|w| w.w.as_str()).collect::<Vec<_>>(),
        ["Hello", "big", "world"]
    );
    assert_eq!(words[1].t, 10.5);
    let single = parse_lrc("[00:10.00]<00:10.00> Only");
    assert!(single[0].words.is_none());
    assert_eq!(single[0].text, "Only");
    assert!(has_word_stamps("a <00:01.00> b"));
    assert!(!has_word_stamps("[00:01.00] b"));
}

#[test]
fn kinds() {
    let mut r = Record::default();
    assert_eq!(kind_of(&r), LyricsKind::None);
    r.plain_lyrics = Some("la".into());
    assert_eq!(kind_of(&r), LyricsKind::Plain);
    r.synced_lyrics = Some("[00:01.00] a".into());
    assert_eq!(kind_of(&r), LyricsKind::Synced);
    r.synced_lyrics = Some("[00:01.00] <00:01.00> a <00:02.00> b".into());
    assert_eq!(kind_of(&r), LyricsKind::Word);
    r.instrumental = Some(true);
    assert_eq!(kind_of(&r), LyricsKind::Instrumental);
}

#[test]
fn shape() {
    let r = Record {
        id: Some(7),
        track_name: Some("T".into()),
        artist_name: Some("A".into()),
        synced_lyrics: Some("[00:01.00] a".into()),
        ..Default::default()
    };
    let l = shape_lyrics(&r, "custom");
    assert_eq!(l.synced.len(), 1);
    assert_eq!(
        (l.meta.origin.as_str(), l.meta.id.as_deref(), l.meta.kind),
        ("custom", Some("7"), LyricsKind::Synced)
    );
    assert_eq!(empty_lyrics().meta.origin, "none");
}
