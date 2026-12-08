use super::*;

fn payload() -> Payload {
    Payload {
        title: "Midnight   City".into(),
        artist: "M83".into(),
        album: "Hurry Up, We're Dreaming".into(),
        artwork: "https://i1.sndcdn.com/a.jpg".into(),
        url: Some("https://soundcloud.com/m83/midnight-city".into()),
        duration_ms: 240_000.0,
        position_ms: 30_000.0,
    }
}

#[test]
fn builds_a_listening_activity_with_timestamps_and_button() {
    let a = build_activity(&payload(), 1_000_000);
    assert_eq!(a.details, "Midnight City");
    assert_eq!(a.state, "M83");
    assert_eq!(a.large_text, "Hurry Up, We're Dreaming");
    assert_eq!(
        a.large_image.as_deref(),
        Some("https://i1.sndcdn.com/a.jpg")
    );
    assert_eq!((a.start, a.end), (Some(970_000), Some(1_210_000)));
    assert_eq!(a.button.map(|b| b.0), Some("Listen on SoundCloud".into()));
}

#[test]
fn omits_optional_parts() {
    let mut p = payload();
    p.title = "Midnight City".into();
    p.album = "midnight city".into();
    p.artwork = "/home/u/cover.jpg".into();
    p.url = Some("https://example.com/x".into());
    p.duration_ms = 0.0;
    let a = build_activity(&p, 5);
    assert_eq!(a.large_text, "Mosaic");
    assert!(a.large_image.is_none());
    assert!(a.button.is_none());
    assert_eq!((a.start, a.end), (None, None));
}

#[test]
fn clip_pads_short_values_and_truncates_long_ones() {
    assert_eq!(clip("", "Unknown track"), "Unknown track");
    assert_eq!(clip("a", "Unknown track"), "a  ");
    assert_eq!(clip("", ""), "—  ");
    assert_eq!(clip("  ", "fb"), "fb  ");
    assert_eq!(clip(&"x".repeat(200), "f").chars().count(), 120);
    assert_eq!(clip("  a \n b ", "f"), "a b");
}
