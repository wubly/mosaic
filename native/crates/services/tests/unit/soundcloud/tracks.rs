use super::*;
use serde_json::json;

fn media() -> Value {
    json!({"transcodings": [
        {"url": "u-hls-opus", "snipped": false, "format": {"protocol": "hls", "mime_type": "audio/ogg; codecs=\"opus\""}},
        {"url": "u-hls-aac", "format": {"protocol": "hls", "mime_type": "audio/mp4; codecs=\"mp4a.40.2\""}},
        {"url": "u-hls-mp3", "format": {"protocol": "hls", "mime_type": "audio/mpeg"}},
        {"url": "u-prog", "format": {"protocol": "progressive", "mime_type": "audio/mpeg"}},
        {"url": "u-snip", "snipped": true, "format": {"protocol": "progressive", "mime_type": "audio/mpeg"}},
        {"url": "u-other", "format": {"protocol": "dash", "mime_type": "audio/mpeg"}}
    ]})
}

#[test]
fn stream_preference_order() {
    let urls: Vec<_> = full_streams(media().get("transcodings"))
        .into_iter()
        .map(|t| t.url)
        .collect();
    assert_eq!(urls, ["u-prog", "u-hls-mp3", "u-hls-aac", "u-hls-opus"]);
}

#[test]
fn slim_track_maps_fields() {
    let raw = json!({"id": 42, "title": "Song", "user": {"username": "Art", "avatar_url": "https://a/avatar-large.jpg"},
        "artwork_url": "https://a/x-large.jpg", "duration": 123000, "permalink_url": "https://soundcloud.com/a/b", "media": media()});
    let t = slim_track(&raw).unwrap();
    assert_eq!(t.id, TrackId::Num(42));
    assert_eq!(t.artwork, "https://a/x-t500x500.jpg");
    assert_eq!(t.thumb, "https://a/x-t300x300.jpg");
    assert_eq!(t.artist, "Art");
    assert!(t.streamable);
    let no_art = json!({"id": 1, "title": "T", "user": {"avatar_url": "https://a/av-large.jpg"}, "media": media()});
    let t = slim_track(&no_art).unwrap();
    assert_eq!(
        (t.artist.as_str(), t.artwork.as_str()),
        ("Unknown", "https://a/av-t500x500.jpg")
    );
}

#[test]
fn playable_filters_unplayable() {
    let list = json!([
        {"id": 1, "title": "ok", "media": media()},
        {"id": 2, "title": "blocked", "policy": "BLOCK", "media": media()},
        {"id": 3, "title": "not streamable", "streamable": false, "media": media()},
        {"id": 4, "title": "no media"},
        {"id": 5, "title": "", "media": media()},
        null,
        {"title": "no id", "media": media()}
    ]);
    let ids: Vec<_> = playable(Some(&list)).into_iter().map(|t| t.id).collect();
    assert_eq!(ids, [TrackId::Num(1)]);
    assert!(playable(None).is_empty());
}
