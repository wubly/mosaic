use super::*;

#[test]
fn events_map_to_commands() {
    assert_eq!(
        command_from(MediaControlEvent::Toggle),
        Some(MediaCommand::Toggle)
    );
    assert_eq!(
        command_from(MediaControlEvent::SetPosition(MediaPosition(
            Duration::from_secs(90)
        ))),
        Some(MediaCommand::SeekTo(90.0))
    );
    assert_eq!(
        command_from(MediaControlEvent::Seek(SeekDirection::Backward)),
        Some(MediaCommand::SeekBy(-5.0))
    );
    assert_eq!(command_from(MediaControlEvent::Quit), None);
}

#[test]
fn covers_become_urls() {
    assert_eq!(cover_url(""), None);
    assert_eq!(
        cover_url("https://x/a.jpg").as_deref(),
        Some("https://x/a.jpg")
    );
    assert_eq!(
        cover_url("/home/u/c/a.jpg").as_deref(),
        Some("file:///home/u/c/a.jpg")
    );
}
