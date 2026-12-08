use super::*;

fn device() -> Device {
    Device {
        id: "d".into(),
        name: "Pixel".into(),
        kind: "Smartphone".into(),
        active: true,
        volume: Some(50),
        restricted: false,
    }
}

#[test]
fn position_runs_on_while_playing_and_stops_at_the_end() {
    let now = Instant::now();
    let mut r = Remote::new(device(), now);
    r.playback.track = Some(
        serde_json::from_value(serde_json::json!({
            "id": "sp:x", "source": "spotify", "title": "t", "artist": "a", "duration": 10000
        }))
        .unwrap(),
    );
    r.playback.progress_ms = 4000;
    r.playback.playing = true;
    assert!((r.position(now + Duration::from_secs(2)) - 6.0).abs() < 1e-6);
    assert_eq!(r.position(now + Duration::from_secs(60)), 10.0);
    r.playback.playing = false;
    assert!((r.position(now + Duration::from_secs(2)) - 4.0).abs() < 1e-6);
}

#[test]
fn device_kinds_read_plainly() {
    assert_eq!(kind_label("Smartphone"), "Phone");
    assert_eq!(kind_label("CastAudio"), "Cast device");
    assert_eq!(kind_label("Hologram"), "Hologram");
}
