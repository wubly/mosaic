use super::*;

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn card(kind: CardKind, id: &str) -> Card {
    Card {
        source: Source::YouTube,
        kind,
        id: id.into(),
        title: "clicked".into(),
        subtitle: String::new(),
        image: "https://clicked".into(),
    }
}

#[test]
fn filtered_searches_give_artist_album_and_playlist_cards() {
    let artists = parse_cards(&fixture("ytm_catalog_search_artists"), CardKind::Artist);
    assert_eq!(artists[0].title, "Daft Punk");
    assert_eq!(artists[0].id, "UCRr1xG_2WIDs18a6cIiCxeA");
    assert_eq!(artists[0].subtitle, "Artist");
    assert!(artists[0].image.starts_with("https://"));

    let albums = parse_cards(&fixture("ytm_catalog_search_albums"), CardKind::Album);
    let discovery = albums.iter().find(|a| a.title == "Discovery").unwrap();
    assert_eq!(discovery.id, "MPREb_7ltM34kr0mH");
    assert_eq!(discovery.subtitle, "2001 · Daft Punk");

    let lists = parse_cards(&fixture("ytm_catalog_search_playlists"), CardKind::Playlist);
    assert_eq!(lists[0].title, "Presenting Daft Punk");
    assert!(lists[0].id.starts_with("VL"));
    assert_eq!(lists[0].subtitle, "YouTube Music");
    assert!(parse_cards(&fixture("ytm_catalog_search_playlists"), CardKind::Artist).is_empty());
}

#[test]
fn album_rows_take_the_albums_artist_and_art() {
    let page = parse_album(
        &fixture("ytm_catalog_album"),
        &card(CardKind::Album, "MPREb_7ltM34kr0mH"),
    );
    assert_eq!(page.card.title, "Discovery");
    assert_eq!(page.card.subtitle, "2001 · Daft Punk");
    assert_eq!(page.tracks.len(), 14);
    let first = &page.tracks[0];
    assert_eq!(first.title, "One More Time");
    assert_eq!(first.artist, "Daft Punk");
    assert_eq!(first.album, "Discovery");
    assert_eq!(first.duration, 321_000);
    assert!(first.artwork.starts_with("https://"));
    let artist = page.artist.unwrap();
    assert_eq!(artist.id, "UCRr1xG_2WIDs18a6cIiCxeA");
    // Rows of an artist's top songs link both pages.
    let top = parse_artist(
        &fixture("ytm_catalog_artist"),
        &card(CardKind::Artist, "UCRr1xG_2WIDs18a6cIiCxeA"),
    );
    assert_eq!(
        top.tracks[0].artist_id.as_deref(),
        Some("UCRr1xG_2WIDs18a6cIiCxeA")
    );
    assert!(top.tracks[0]
        .album_id
        .as_deref()
        .is_some_and(|a| a.starts_with("MPREb_")));
    assert_eq!(artist.kind, CardKind::Artist);
}

#[test]
fn artist_pages_have_top_songs_and_releases_only() {
    let page = parse_artist(
        &fixture("ytm_catalog_artist"),
        &card(CardKind::Artist, "UCRr1xG_2WIDs18a6cIiCxeA"),
    );
    assert_eq!(page.card.title, "Daft Punk");
    assert_eq!(
        page.card.image, "https://clicked",
        "the round card picture stays"
    );
    assert!(page.tracks.len() >= 5);
    let top = &page.tracks[0];
    assert_eq!(
        top.album, "Random Access Memories",
        "plays are not an album"
    );
    assert!(top.artist.starts_with("Daft Punk"));
    assert!(page.albums.iter().any(|a| a.title == "Discovery"));
    assert!(page.albums.iter().any(|a| a.subtitle.ends_with("Single")));
    assert!(page.albums.iter().all(|a| a.kind == CardKind::Album));
    assert!(
        page.albums.iter().all(|a| a.id.starts_with("MPREb_")),
        "no videos, playlists or related artists"
    );
}

#[tokio::test]
async fn playlists_read_their_rows() {
    let page = fixture("ytm_catalog_playlist");
    let header = playlist_header(&page, &card(CardKind::Playlist, "VLx"));
    assert_eq!(header.title, "Presenting Daft Punk");
    let tracks = crawl(
        |_| std::future::ready(Ok(page.clone())),
        "VLx",
        TRACK_SHELVES,
        "musicResponsiveListItemRenderer",
        |row| song_row(row, None),
    )
    .await
    .unwrap();
    assert!(tracks.len() > 30);
    assert_eq!(tracks[0].title, "Technologic");
    assert_eq!(tracks[0].artist, "Daft Punk");
    assert!(tracks[0].duration > 0);
}

#[test]
fn subtitles_read_like_the_other_services() {
    let s = |p: &[&str]| p.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(
        card_subtitle(CardKind::Album, &s(&["Single", "2023"])),
        "2023 · Single"
    );
    assert_eq!(
        card_subtitle(CardKind::Album, &s(&["EP", "Artist", "2020"])),
        "2020 · EP"
    );
    assert_eq!(
        card_subtitle(CardKind::Playlist, &s(&["Christian", "753 views"])),
        "Christian"
    );
}
