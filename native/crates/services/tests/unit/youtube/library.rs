use super::*;

fn fixture(name: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// Serves fixtures by request: the first request returns `first`, a continuation returns the
/// fixture its token names.
fn server(
    first: &'static str,
    next: &'static [(&'static str, &'static str)],
) -> impl FnMut(Value) -> std::future::Ready<Result<Value>> {
    move |body: Value| {
        let name = match body["continuation"].as_str() {
            None => first,
            Some(t) => next.iter().find(|(k, _)| *k == t).expect("known token").1,
        };
        std::future::ready(Ok(fixture(name)))
    }
}

#[tokio::test]
async fn liked_songs_follow_continuations_and_skip_unplayable_rows() {
    let fetch = server(
        "yt_library_liked_page1.json",
        &[("TOKEN_PAGE_2", "yt_library_liked_page2.json")],
    );
    let tracks = crawl(
        fetch,
        "VLLM",
        TRACK_SHELVES,
        "musicResponsiveListItemRenderer",
        parse_track,
    )
    .await
    .unwrap();
    let ids: Vec<_> = tracks.iter().map(|t| t.id.key()).collect();
    assert_eq!(ids, ["yt:sWcLccMuCA8", "yt:q6sQeUkyWPc", "yt:-yNHlKAzyVA"]);
    let xtal = &tracks[0];
    assert_eq!(xtal.source, mosaic_core::model::Source::YouTube);
    assert_eq!(xtal.video_id.as_deref(), Some("sWcLccMuCA8"));
    assert_eq!(xtal.title, "Xtal");
    assert_eq!(xtal.artist, "Aphex Twin");
    assert_eq!(xtal.album, "Selected Ambient Works 85-92");
    assert_eq!(xtal.duration, 294_000);
    assert_eq!(
        xtal.artwork,
        "https://lh3.googleusercontent.com/a=w544-h544-l90-rj"
    );
    assert_eq!(tracks[1].artist, "Steven Jeffries & Mary Carewe");
    assert_eq!(tracks[1].duration, 4_145_000);
}

#[tokio::test]
async fn playlist_reads_only_its_own_shelf_and_the_append_continuation() {
    let fetch = server(
        "yt_library_playlist_page1.json",
        &[("PL_TOKEN_2", "yt_library_playlist_page2.json")],
    );
    let tracks = crawl(
        fetch,
        "VLPLchill",
        TRACK_SHELVES,
        "musicResponsiveListItemRenderer",
        parse_track,
    )
    .await
    .unwrap();
    let ids: Vec<_> = tracks.iter().map(|t| t.id.key()).collect();
    assert_eq!(ids, ["yt:dQw4w9WgXcQ", "yt:sWcLccMuCA8"], "no suggestions");
    assert_eq!(
        tracks[0].artist, "Rick Astley",
        "the Topic suffix is dropped"
    );
    assert_eq!(tracks[1].album, "SAW 85-92");
}

#[tokio::test]
async fn library_playlists_skip_the_new_button_and_likes() {
    let fetch = server(
        "yt_library_playlists.json",
        &[("GRID_TOKEN_2", "yt_library_playlists_page2.json")],
    );
    let lists = crawl(
        fetch,
        "FEmusic_liked_playlists",
        GRID,
        "musicTwoRowItemRenderer",
        parse_playlist,
    )
    .await
    .unwrap();
    assert_eq!(
        lists,
        [
            ("Chill".to_string(), "PLchill".to_string()),
            ("Gym".to_string(), "PLgym".to_string()),
            ("Focus".to_string(), "PLfocus".to_string()),
        ]
    );
}

#[test]
fn artists_come_with_their_browse_ids() {
    let response = fixture("yt_library_artists.json");
    let p = page(&response, TRACK_SHELVES, "musicResponsiveListItemRenderer");
    assert!(p.next.is_none());
    let artists: Vec<_> = p.rows.into_iter().filter_map(parse_artist).collect();
    assert_eq!(
        artists,
        [
            (
                "Aphex Twin".to_string(),
                "UCqzXGgtNXPUG0nR3tjfQmTg".to_string()
            ),
            ("Boards of Canada".to_string(), "UCkey".to_string()),
        ]
    );
}

#[tokio::test]
async fn a_repeated_token_ends_the_crawl() {
    let looping = |_body: Value| {
        std::future::ready(Ok(json!({"musicShelfContinuation": {
            "contents": [],
            "continuations": [{"nextContinuationData": {"continuation": "SAME"}}],
        }})))
    };
    let out = crawl(
        looping,
        "x",
        TRACK_SHELVES,
        "musicResponsiveListItemRenderer",
        parse_track,
    )
    .await
    .unwrap();
    assert!(out.is_empty());
}
