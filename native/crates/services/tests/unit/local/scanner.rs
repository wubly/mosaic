use super::*;

fn id() -> TrackId {
    TrackId::Str("local:x".into())
}

#[test]
fn filename_parsing() {
    let t = fallback_track(Path::new("/m/Rock/Artist Name - Song Title.mp3"), id());
    assert_eq!(
        (t.artist.as_str(), t.title.as_str(), t.folder.as_deref()),
        ("Artist Name", "Song Title", Some("Rock"))
    );

    let t = fallback_track(Path::new("/m/just a title.flac"), id());
    assert_eq!(
        (t.artist.as_str(), t.title.as_str()),
        ("Unknown artist", "just a title")
    );

    let t = fallback_track(Path::new("/m/A - B - C.ogg"), id());
    assert_eq!((t.artist.as_str(), t.title.as_str()), ("A", "B - C"));

    let t = fallback_track(Path::new("/m/no-dash-spaces.mp3"), id());
    assert_eq!(t.title, "no-dash-spaces");
    assert!(t.streamable && t.source == Source::Local);
}

#[test]
fn audio_extension_filter() {
    assert!(is_audio(Path::new("a.MP3")));
    assert!(is_audio(Path::new("a.opus")));
    assert!(!is_audio(Path::new("a.txt")));
    assert!(!is_audio(Path::new("mp3")));
}

#[test]
fn sorting_ignores_case_and_accents() {
    let mut v = vec![
        fallback_track(Path::new("/m/b - z.mp3"), id()),
        fallback_track(Path::new("/m/Ágata - y.mp3"), id()),
        fallback_track(Path::new("/m/a - a.mp3"), id()),
    ];
    sort_tracks(&mut v);
    let artists: Vec<_> = v.iter().map(|t| t.artist.as_str()).collect();
    assert_eq!(artists, ["a", "Ágata", "b"]);
}

#[tokio::test]
async fn scans_directory_with_cache_and_sidecar() {
    let dir = tempfile::tempdir().unwrap();
    let music = dir.path().join("music");
    std::fs::create_dir_all(music.join("sub")).unwrap();
    std::fs::write(music.join("A - One.mp3"), b"not really audio").unwrap();
    std::fs::write(music.join("A - One.lrc"), b"[00:01.00]hi").unwrap();
    std::fs::write(music.join("sub").join("Two.flac"), b"x").unwrap();
    std::fs::write(music.join("notes.txt"), b"x").unwrap();

    let dirs = mosaic_core::storage::Dirs::with_root(dir.path().join("data"));
    let services = Services::new(dirs, Default::default()).unwrap();
    let tracks = services
        .scan_paths(&[music.to_string_lossy().into_owned()])
        .await
        .unwrap();
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0].title, "One");
    assert!(tracks[0]
        .lrc_path
        .as_deref()
        .is_some_and(|p| p.ends_with("A - One.lrc")));
    assert!(tracks[1].lrc_path.is_none());
    assert!(services.local_path(&tracks[0].id).is_some());

    let again = services
        .scan_paths(&[music.to_string_lossy().into_owned()])
        .await
        .unwrap();
    assert_eq!(again.len(), 2);
}
