use super::*;

fn track_json() -> Value {
    json!({
        "id": "4uLU6hMCjMI75M1A2tKUQC", "uri": "spotify:track:4uLU6hMCjMI75M1A2tKUQC", "name": "Never Gonna Give You Up",
        "artists": [{"id": "a1", "name": "Rick Astley"}, {"id": "a2", "name": "Guest"}],
        "album": {"id": "al1", "name": "Whenever You Need Somebody",
            "images": [{"url": "big"}, {"url": "mid"}, {"url": "small"}]},
        "duration_ms": 213573, "external_urls": {"spotify": "https://open.spotify.com/track/x"}
    })
}

#[test]
fn slim_maps_the_js_fields() {
    let t = slim(&track_json());
    assert_eq!(t.id.key(), "sp:4uLU6hMCjMI75M1A2tKUQC");
    assert_eq!(t.artist, "Rick Astley, Guest");
    assert_eq!((t.artwork.as_str(), t.thumb.as_str()), ("big", "mid"));
    assert_eq!(t.duration, 213_573);
    assert_eq!(t.artist_id.as_deref(), Some("a1"));
    assert_eq!(t.album_id.as_deref(), Some("al1"));
    assert_eq!(
        t.uri.as_deref(),
        Some("spotify:track:4uLU6hMCjMI75M1A2tKUQC")
    );
    assert!(t.streamable);
}

#[test]
fn usable_drops_unplayable_and_incomplete_tracks() {
    let mut blocked = track_json();
    blocked["is_playable"] = json!(false);
    let no_uri = json!({"id": "x", "name": "n"});
    let list = [track_json(), blocked, no_uri, Value::Null];
    assert_eq!(usable(&list).len(), 1);
}

#[test]
fn cards_use_the_second_image_and_year_prefix() {
    let album = json!({"id": "a", "name": "N", "artists": [{"id": "x", "name": "A"}], "images": [{"url": "1"}, {"url": "2"}], "release_date": "1987-11-12", "album_type": "album"});
    let c = album_card(&album);
    assert_eq!(
        (c.image.as_str(), c.year.as_str(), c.kind.as_str()),
        ("2", "1987", "album")
    );
    let a = artist_card(
        &json!({"id": "x", "name": "N", "images": [{"url": "only"}], "followers": {"total": 5}, "genres": ["pop"]}),
    );
    assert_eq!(
        (a.image.as_str(), a.followers, a.genres.len()),
        ("only", Some(5), 1)
    );
    assert_eq!(artist_card(&json!({"id": "x", "name": "N"})).image, "");
}
