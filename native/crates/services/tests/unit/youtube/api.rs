use super::*;
use serde_json::json;

#[test]
fn iso_durations_become_seconds() {
    assert_eq!(iso_seconds("PT3M33S"), 213);
    assert_eq!(iso_seconds("PT1H2M3S"), 3723);
    assert_eq!(iso_seconds("P1DT1S"), 86_401);
    assert_eq!(iso_seconds("PT45S"), 45);
    assert_eq!(iso_seconds("P0D"), 0);
    assert_eq!(iso_seconds(""), 0);
}

fn video() -> Value {
    json!({
        "id": "dQw4w9WgXcQ",
        "snippet": {
            "title": "Rick &amp; Roll &#39;87",
            "channelTitle": "Rick Astley - Topic",
            "liveBroadcastContent": "none",
            "thumbnails": {"medium": {"url": "https://i/m.jpg"}, "high": {"url": "https://i/h.jpg"}}
        },
        "contentDetails": {"duration": "PT3M33S"}
    })
}

#[test]
fn videos_become_youtube_tracks() {
    let t = slim_video(&video()).expect("track");
    assert_eq!(t.id.key(), "yt:dQw4w9WgXcQ");
    assert_eq!(t.source, Source::YouTube);
    assert_eq!(t.title, "Rick & Roll '87");
    assert_eq!(t.artist, "Rick Astley");
    assert_eq!(t.duration, 213_000);
    assert_eq!(t.artwork, "https://i/h.jpg");
    assert_eq!(t.thumb, "https://i/m.jpg");
    assert_eq!(t.video_id.as_deref(), Some("dQw4w9WgXcQ"));
}

#[test]
fn live_and_zero_length_videos_are_dropped() {
    let mut live = video();
    live["snippet"]["liveBroadcastContent"] = json!("live");
    assert!(slim_video(&live).is_none());
    let mut empty = video();
    empty["contentDetails"]["duration"] = json!("P0D");
    assert!(slim_video(&empty).is_none());
}
