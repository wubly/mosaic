use super::*;

#[test]
fn parses_web_and_uri_forms() {
    let r = parse_spotify_url("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc")
        .unwrap();
    assert_eq!(
        (r.kind, r.id.as_str()),
        (Kind::Playlist, "37i9dQZF1DXcBWIGoYBM5M")
    );
    let r =
        parse_spotify_url("https://open.spotify.com/intl-de/album/4aawyAB9vmqN3uQ7FjRGTy").unwrap();
    assert_eq!(r.kind, Kind::Album);
    let r = parse_spotify_url("spotify:playlist:abc123").unwrap();
    assert_eq!(r.id, "abc123");
    assert_eq!(parse_spotify_url("https://example.com/playlist/abc"), None);
    assert_eq!(parse_spotify_url("spotify:track:abc"), None);
    assert_eq!(parse_spotify_url(""), None);
}
