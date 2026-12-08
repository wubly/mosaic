use super::*;

fn sp(id: &str) -> Track {
    serde_json::from_value(json!({
        "id": format!("sp:{id}"),
        "source": "spotify",
        "uri": format!("spotify:track:{id}"),
        "title": id,
        "artist": "a",
    }))
    .unwrap()
}

fn sc(id: &str) -> Track {
    serde_json::from_value(json!({
        "id": format!("sc:{id}"),
        "source": "soundcloud",
        "title": id,
        "artist": "a",
    }))
    .unwrap()
}

#[test]
fn parses_player_state() {
    let v = json!({
        "device": { "id": "d1", "name": "Pixel", "type": "Smartphone", "is_active": true,
                    "volume_percent": 40, "supports_volume": true, "is_restricted": false },
        "is_playing": true,
        "progress_ms": 61000,
        "shuffle_state": true,
        "repeat_state": "track",
        "item": { "type": "track", "id": "t1", "uri": "spotify:track:t1", "name": "Song",
                  "duration_ms": 200000, "artists": [{ "name": "Band", "id": "a1" }],
                  "album": { "name": "LP", "id": "al1", "images": [] } }
    });
    let p = Playback::from_json(&v);
    let d = p.device.unwrap();
    assert_eq!(
        (d.name.as_str(), d.volume, d.active),
        ("Pixel", Some(40), true)
    );
    assert!(p.playing && p.shuffle);
    assert_eq!(p.repeat, Repeat::Track);
    assert_eq!(p.progress_ms, 61000);
    let t = p.track.unwrap();
    assert_eq!((t.title.as_str(), t.artist.as_str()), ("Song", "Band"));
}

#[test]
fn no_volume_when_unsupported() {
    let d = Device::from_json(&json!({ "id": "x", "name": "TV", "type": "TV",
        "volume_percent": 100, "supports_volume": false }))
    .unwrap();
    assert_eq!(d.volume, None);
}

#[test]
fn episodes_have_no_track() {
    let v = json!({ "is_playing": true, "item": { "type": "episode", "name": "Pod" } });
    assert!(Playback::from_json(&v).track.is_none());
}

#[test]
fn window_skips_other_services_and_finds_offset() {
    let list = vec![sp("a"), sc("b"), sp("c"), sp("d")];
    let (uris, offset) = playable_window(&list, 2).unwrap();
    assert_eq!(
        uris,
        ["spotify:track:a", "spotify:track:c", "spotify:track:d"]
    );
    assert_eq!(offset, 1);
    assert!(playable_window(&list, 1).is_none());
}

#[test]
fn window_caps_at_one_hundred() {
    let list: Vec<Track> = (0..300).map(|i| sp(&i.to_string())).collect();
    let (uris, offset) = playable_window(&list, 200).unwrap();
    assert_eq!(uris.len(), 100);
    assert_eq!(uris[offset], "spotify:track:200");
}

#[test]
fn repeat_cycles() {
    assert_eq!(Repeat::Off.next(), Repeat::Context);
    assert_eq!(Repeat::Context.next(), Repeat::Track);
    assert_eq!(Repeat::Track.next(), Repeat::Off);
}
