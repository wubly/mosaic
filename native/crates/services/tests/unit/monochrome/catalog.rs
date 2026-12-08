use super::*;
use serde_json::json;

fn clicked(kind: CardKind) -> Card {
    Card {
        source: Source::Monochrome,
        kind,
        id: "x".into(),
        title: "clicked".into(),
        subtitle: String::new(),
        image: String::new(),
    }
}

#[test]
fn search_hits_become_cards() {
    let a = artist_card(
        &json!({"id": "1535", "artistId": "1535", "name": "Daft Punk",
        "displayName": "Daft Punk", "avatar": "https://tracks.monochrome.st/a.jpg"}),
    )
    .unwrap();
    assert_eq!((a.id.as_str(), a.title.as_str()), ("1535", "Daft Punk"));
    let r = release_card(
        &json!({"id": "155", "releaseId": "155", "title": "Discovery",
        "artistNames": ["Daft Punk"], "releaseDate": "2001-03-12T00:00:00.000Z",
        "releaseType": "ALBUM", "artwork": "https://tracks.monochrome.st/r.jpg"}),
    )
    .unwrap();
    assert_eq!(r.subtitle, "2001 · Daft Punk");
    let single = release_card(&json!({"releaseId": "9", "title": "S",
        "releaseType": "SINGLE", "releaseDate": "2023-01-01"}))
    .unwrap();
    assert_eq!(single.subtitle, "2023 · Single");
}

#[test]
fn artist_pages_merge_release_lists_once() {
    let album = json!({"releaseId": "1", "title": "A", "releaseType": "ALBUM",
        "artists": [{"artistId": "9", "displayName": "D"}]});
    let page = parse_artist(
        &json!({"artistId": "9", "displayName": "D",
            "topTracks": [{"trackId": "5", "title": "T", "duration": 200000,
                           "artists": [{"artistId": "9", "displayName": "D"}]}],
            "albums": [album.clone()], "singles": [album,
                {"releaseId": "2", "title": "B", "releaseType": "SINGLE"}]}),
        &clicked(CardKind::Artist),
    );
    assert_eq!(page.card.title, "D");
    assert_eq!(page.tracks.len(), 1);
    let ids: Vec<_> = page.albums.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["1", "2"]);
}

#[test]
fn release_tracks_take_the_release_title_and_art() {
    let page = parse_release(
        &json!({"releaseId": "1", "title": "Discovery", "artwork": "https://r.jpg",
            "artists": [{"artistId": "9", "displayName": "Daft Punk"}],
            "tracks": [{"trackId": "5", "title": "One More Time", "duration": 320357,
                        "artists": [{"artistId": "9", "displayName": "Daft Punk"}]}]}),
        &clicked(CardKind::Album),
    );
    assert_eq!(page.tracks[0].album, "Discovery");
    assert_eq!(page.tracks[0].artwork, "https://r.jpg");
    assert_eq!(page.artist.unwrap().id, "9");
}
