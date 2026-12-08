use super::*;

fn page(entity: &str) -> String {
    format!(
        r#"<html><script id="__NEXT_DATA__" type="application/json">{{"props":{{"pageProps":{{"state":{{"data":{{"entity":{entity}}}}}}}}}}}</script></html>"#
    )
}

#[test]
fn parses_a_playlist_entity() {
    let html = page(
        r#"{"name":"Road trip","subtitle":"alice","coverArt":{"sources":[{"url":"https://i.scdn.co/x"}]},
        "trackList":[{"title":"Song A","subtitle":"Artist A","duration":200000},{"title":"","subtitle":"x"},{"title":"Song B","subtitle":"B1, B2"}]}"#,
    );
    let got = parse_embed(&html).unwrap();
    assert_eq!(got.name, "Road trip");
    assert_eq!(got.owner, "alice");
    assert_eq!(got.cover, "https://i.scdn.co/x");
    assert_eq!(got.tracks.len(), 2);
    assert_eq!(
        got.tracks[1],
        RemoteTrack {
            title: "Song B".into(),
            artist: "B1, B2".into(),
            duration: 0
        }
    );
}

#[test]
fn rejects_empty_or_missing_data() {
    assert!(parse_embed("<html></html>").is_none());
    assert!(parse_embed(&page(r#"{"name":"x","trackList":[]}"#)).is_none());
    assert!(parse_embed(&page(r#"{"name":"x"}"#)).is_none());
}

#[test]
fn falls_back_to_title_and_a_default_name() {
    assert_eq!(
        parse_embed(&page(r#"{"title":"T","trackList":[{"title":"a"}]}"#))
            .unwrap()
            .name,
        "T"
    );
    assert_eq!(
        parse_embed(&page(r#"{"trackList":[{"title":"a"}]}"#))
            .unwrap()
            .name,
        "Spotify playlist"
    );
}
