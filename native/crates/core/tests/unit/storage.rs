use super::*;
use crate::model::TrackId;
use serde_json::json;

fn fixture() -> Value {
    let sc = json!({"id": 123456789u64, "source": "soundcloud", "title": "Song", "artist": "Artist",
        "album": "", "artwork": "https://i1.sndcdn.com/a-t500x500.jpg", "thumb": "https://i1.sndcdn.com/a-t200x200.jpg",
        "duration": 215000, "permalink": "https://soundcloud.com/a/b", "streamable": true, "customField": {"x": [1, 2.5]}});
    let local = json!({"id": "local:0123456789abcdef", "source": "local", "title": "Local", "artist": "L",
        "album": "Alb", "artwork": "media://art/0123456789abcdef.jpg", "thumb": "media://art/0123456789abcdef-s.jpg",
        "duration": 180000, "streamable": true, "folder": "/m", "lrcPath": "/m/a.lrc"});
    let spotify = json!({"id": "sp:abc", "source": "spotify", "title": "Sp", "artist": "S", "album": "",
        "artwork": "", "thumb": "", "duration": 1000, "streamable": true,
        "uri": "spotify:track:abc", "artistId": "ar", "albumId": "al"});
    let youtube = json!({"id": "yt:xyz", "source": "youtube", "title": "Yt", "artist": "Y", "album": "",
        "artwork": "", "thumb": "", "duration": 1000, "streamable": true, "videoId": "xyz"});
    json!({
        "likes": [sc, local],
        "playlists": [{"id": "k3j2h1x9", "name": "Mix", "tracks": [spotify, youtube]}],
        "history": [{"track": sc, "at": 1732000000000i64}],
        "plays": {"123456789": {"track": sc, "count": 3, "seconds": 615}, "local:0123456789abcdef": {"track": local, "count": 1, "seconds": 12.5}},
        "days": {"2026-11-22": 1830, "2026-11-21": 60.5},
        "sources": ["/home/u/Music"],
        "settings": {"autoplay": true, "crossfade": 6, "fadePause": true, "skipSilence": true, "ytVideo": false,
            "leveling": false, "normalize": true, "mixedSources": false, "eqOn": true, "eqGains": [0, 1.5, -2, 0, 3], "eqPreset": "Flat", "speed": 1, "volume": 0.8,
            "shuffle": false, "repeat": "all", "lyricsOpen": true, "presence": true, "barHeight": 100, "sideWidth": 360,
            "futureSetting": "kept"},
        "session": {"queue": [sc], "index": 0, "position": 42.3},
        "topLevelUnknown": 7
    })
}

#[test]
fn store_round_trips_losslessly() {
    let original = fixture();
    let store: Store = serde_json::from_value(original.clone()).unwrap();
    let out = serde_json::to_value(&store).unwrap();
    assert_eq!(out, original);
    let again: Store = serde_json::from_value(out.clone()).unwrap();
    assert_eq!(serde_json::to_value(&again).unwrap(), out);
}

#[test]
fn numeric_and_string_ids_stay_distinct() {
    let store: Store = serde_json::from_value(fixture()).unwrap();
    assert_eq!(store.likes[0].id, TrackId::Num(123456789));
    assert_ne!(TrackId::Num(5), TrackId::Str("5".into()));
    assert_eq!(store.likes[1].id.key(), "local:0123456789abcdef");
}

#[test]
fn empty_store_gets_defaults() {
    let store: Store = serde_json::from_value(json!({"settings": {"volume": 0.3}})).unwrap();
    assert_eq!(store.settings.volume, 0.3);
    assert!(store.settings.autoplay);
    assert_eq!(store.settings.side_width, 360.0);
    assert!(store.likes.is_empty());
}

#[test]
fn local_id_matches_electron() {
    // node -e "console.log('local:'+require('crypto').createHash('sha1').update('/home/u/Music/a.mp3'.toLowerCase()).digest('hex').slice(0,16))"
    assert_eq!(
        TrackId::for_local_path("/home/u/Music/A.mp3"),
        TrackId::Str("local:7122d348d2875f64".into())
    );
}

#[test]
fn config_reset_keeps_only_whitelisted_keys() {
    let config: Config = serde_json::from_value(json!({
        "name": "N", "onboarded": true, "clientId": "cid", "closeToTray": false, "genius": true,
        "beta": false, "spotifyClientId": "sp", "lowMemory": true
    }))
    .unwrap();
    let reset = serde_json::to_value(config.reset()).unwrap();
    assert_eq!(
        reset,
        json!({"clientId": "cid", "closeToTray": false, "genius": true, "spotifyClientId": "sp"})
    );
    assert!(Config::default().close_to_tray());
}

#[test]
fn atomic_write_and_corrupt_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub").join("f.json");
    write_json_atomic(&path, &json!({"a": 1})).unwrap();
    assert!(!dir.path().join("sub").join("f.json.tmp").exists());
    assert_eq!(read_json::<Value>(&path), json!({"a": 1}));
    fs::write(&path, b"{nope").unwrap();
    assert_eq!(read_json::<Config>(&path).name, None);
    assert!(dir.path().join("sub").join("f.json.corrupt").exists());
    assert_eq!(
        read_json::<Value>(&dir.path().join("missing.json")),
        Value::Null
    );
}

#[test]
fn saver_debounces_and_flushes_on_drop() {
    let dir = tempfile::tempdir().unwrap();
    let dirs = Dirs::with_root(dir.path());
    let saver = Saver::new(&dirs);
    let mut store = Store::default();
    store.sources.push("/a".into());
    saver.schedule(&store);
    assert!(!dirs.file(STORE_FILE).exists());
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(load_store(&dirs).sources, ["/a"]);
    store.sources.push("/b".into());
    saver.schedule(&store);
    drop(saver);
    assert_eq!(load_store(&dirs).sources, ["/a", "/b"]);
}

#[test]
fn migrates_legacy_install() {
    let root = tempfile::tempdir().unwrap();
    let legacy = root.path().join("legacy");
    fs::create_dir_all(legacy.join("covers")).unwrap();
    fs::write(legacy.join("covers").join("ab.jpg"), b"jpg").unwrap();
    fs::write(
        legacy.join(STORE_FILE),
        serde_json::to_vec(&fixture()).unwrap(),
    )
    .unwrap();
    fs::write(legacy.join(CONFIG_FILE), br#"{"name":"N"}"#).unwrap();
    fs::write(legacy.join(LOCAL_CACHE_FILE), b"{}").unwrap();

    let dirs = Dirs::with_root(root.path().join("new"))
        .with_legacy(vec![root.path().join("none"), legacy.clone()]);
    assert_eq!(migrate_legacy(&dirs).unwrap(), Some(legacy.clone()));

    assert!(dirs.covers().join("ab.jpg").exists());
    assert!(!dirs.file(LOCAL_CACHE_FILE).exists());
    assert_eq!(load_config(&dirs).name.as_deref(), Some("N"));
    assert_eq!(
        fs::read_to_string(dirs.file(MIGRATED_MARKER)).unwrap(),
        legacy.to_string_lossy()
    );

    let store = load_store(&dirs);
    let expected = dirs
        .covers()
        .join("0123456789abcdef.jpg")
        .to_string_lossy()
        .into_owned();
    assert_eq!(store.likes[1].artwork, expected);
    assert!(store.likes[1].thumb.ends_with("0123456789abcdef-s.jpg"));
    assert!(store.plays["local:0123456789abcdef"]
        .track
        .artwork
        .starts_with(dirs.covers().to_str().unwrap()));

    assert_eq!(migrate_legacy(&dirs).unwrap(), None);
}
