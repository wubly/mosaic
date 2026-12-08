use super::*;

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn home_shelves_keep_their_songs_and_cards() {
    let shelves = parse_home(&fixture("ytm_home"));
    assert!(shelves.len() >= 2);
    assert!(shelves.iter().any(|s| !s.cards.is_empty()));
    assert!(shelves.iter().any(|s| !s.tracks.is_empty()));
    for s in &shelves {
        assert!(!s.title.is_empty());
        assert!(s
            .cards
            .iter()
            .all(|c| !c.id.is_empty() && !c.title.is_empty()));
    }
}

#[test]
fn library_playlists_drop_likes_and_buttons() {
    let lists = library_cards(&fixture("yt_library_playlists"), CardKind::Playlist);
    let ids: Vec<_> = lists.iter().map(|c| c.id.as_str()).collect();
    assert!(!ids.contains(&"VLLM"));
    assert!(ids.iter().all(|id| id.starts_with("VL")), "{ids:?}");
    assert!(!lists.is_empty());
}

#[test]
fn listen_again_tiles_play_songs() {
    let tile = json!({
        "title": {"runs": [{"text": "Xtal"}]},
        "subtitle": {"runs": [{"text": "Song"}, {"text": " • "}, {"text": "Aphex Twin"}]},
        "navigationEndpoint": {"watchEndpoint": {"videoId": "sWcLccMuCA8"}},
        "thumbnailRenderer": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [
            {"url": "https://lh3.googleusercontent.com/x=w120-h120-l90-rj"}]}}}
    });
    let t = tile_song(&tile).unwrap();
    assert_eq!(
        (t.title.as_str(), t.artist.as_str()),
        ("Xtal", "Aphex Twin")
    );
    assert!(tile_song(&json!({"navigationEndpoint": {"browseEndpoint": {}}})).is_none());
}

#[test]
fn history_rows_are_songs_once_each() {
    let history = json!({"contents": {"sectionListRenderer": {"contents": [
        {"musicShelfRenderer": {"title": {"runs": [{"text": "Today"}]}, "contents": [
            {"musicResponsiveListItemRenderer": {
                "playlistItemData": {"videoId": "sWcLccMuCA8"},
                "flexColumns": [
                    {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Xtal"}]}}},
                    {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Aphex Twin"}]}}},
                    {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Selected Ambient Works 85-92"}]}}}
                ],
                "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": {"text": {"runs": [{"text": "4:54"}]}}}]
            }}]}},
        {"musicShelfRenderer": {"title": {"runs": [{"text": "Yesterday"}]}, "contents": [
            {"musicResponsiveListItemRenderer": {
                "playlistItemData": {"videoId": "sWcLccMuCA8"},
                "flexColumns": [
                    {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Xtal"}]}}}
                ]}}]}}
    ]}}});
    let recent = parse_history(&history);
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].album, "Selected Ambient Works 85-92");
    assert_eq!(recent[0].duration, 294_000);
}
