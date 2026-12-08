use super::*;
use mosaic_core::model::TrackId;

fn card(kind: CardKind, title: &str, subtitle: &str) -> Card {
    Card {
        source: Source::YouTube,
        kind,
        id: title.into(),
        title: title.into(),
        subtitle: subtitle.into(),
        image: String::new(),
    }
}

fn song(title: &str, artist: &str) -> Track {
    let mut t: Track = serde_json::from_value(serde_json::json!({
        "id": "x", "source": "youtube", "title": title, "artist": artist,
        "duration": 1000
    }))
    .unwrap();
    t.id = TrackId::Str(format!("yt:{title}"));
    t
}

fn daft_punk() -> Found {
    Found {
        tracks: vec![
            song("One More Time", "Daft Punk"),
            song(
                "Get Lucky (feat. Pharrell Williams)",
                "Daft Punk, Pharrell Williams",
            ),
            song("Blinding Lights", "The Weeknd"),
        ],
        artists: vec![
            card(CardKind::Artist, "Daft Punk", "Artist"),
            card(CardKind::Artist, "Thomas Bangalter", "Artist"),
        ],
        albums: vec![
            card(CardKind::Album, "Discovery", "2001 · Daft Punk"),
            card(CardKind::Album, "Blinding Lights", "2019 · Single"),
        ],
        playlists: vec![card(
            CardKind::Playlist,
            "Presenting Daft Punk",
            "YouTube Music",
        )],
    }
}

fn first(query: &str) -> Section {
    section_order(query, &daft_punk())[0]
}

#[test]
fn the_section_a_query_names_comes_first() {
    assert_eq!(first("Daft Punk"), Section::Artists);
    assert_eq!(first("daft punk"), Section::Artists, "any case");
    assert_eq!(first("one more time"), Section::Songs);
    assert_eq!(first("Daft Punk - One More Time"), Section::Songs);
    assert_eq!(first("one more time daft punk"), Section::Songs);
    assert_eq!(
        first("get lucky"),
        Section::Songs,
        "a feat. tail doesn't matter"
    );
    assert_eq!(first("discovery"), Section::Albums);
    assert_eq!(first("daft punk discovery"), Section::Albums);
    assert_eq!(first("daft punk playlist"), Section::Playlists);
    assert_eq!(
        first("blinding lights"),
        Section::Songs,
        "a single doesn't beat its song"
    );
    let mut remixes = daft_punk();
    remixes.playlists = vec![card(CardKind::Playlist, "Daft Punk Remixes and More", "x")];
    assert_ne!(
        section_order("daft punk remixes", &remixes)[0],
        Section::Playlists,
        "a playlist named after the query's start isn't what was asked for"
    );
}

#[test]
fn half_typed_names_count_and_nothing_much_keeps_songs_first() {
    assert_eq!(first("daft pu"), Section::Artists);
    assert_eq!(section_order("zzz", &daft_punk()), DEFAULT_ORDER);
    assert_eq!(section_order("daft punk", &Found::default()), DEFAULT_ORDER);
    // Every section once, whatever the order.
    let mut order = section_order("discovery", &daft_punk()).to_vec();
    order.sort_by_key(|s| *s as u8);
    assert_eq!(order, DEFAULT_ORDER);
}

#[test]
fn names_compare_without_accents_or_punctuation() {
    assert_eq!(norm("Beyoncé — Halo!"), "beyonce halo");
    assert_eq!(lead_artist("Daft Punk, Pharrell Williams"), "Daft Punk");
    assert_eq!(lead_artist("Kanye West feat. Jay-Z"), "Kanye West");
}
