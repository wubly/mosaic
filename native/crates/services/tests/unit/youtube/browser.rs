use super::*;

#[test]
fn only_youtube_cookies_make_the_header_and_only_when_signed_in() {
    let jar = [
        ("SID", "1", ".youtube.com"),
        ("SAPISID", "abc", ".youtube.com"),
        ("SAPISID", "other", ".google.com"),
        ("LOGIN_INFO", "x", "music.youtube.com"),
        ("NID", "n", ".google.com"),
    ];
    assert_eq!(
        cookie_header(jar.iter().copied()).as_deref(),
        Some("SID=1; SAPISID=abc; LOGIN_INFO=x")
    );
    let signed_out = [
        ("YSC", "y", ".youtube.com"),
        ("SAPISID", "g", ".google.com"),
    ];
    assert_eq!(cookie_header(signed_out.iter().copied()), None);
}

#[test]
fn the_page_config_gives_the_visitor_and_the_account() {
    let (visitor, account) = page_config(r#"["CgtWSVNJVE9S","112233||445566"]"#);
    assert_eq!(visitor.as_deref(), Some("CgtWSVNJVE9S"));
    assert_eq!(account.as_deref(), Some("112233"));
    assert_eq!(page_config(r#"["",""]"#), (None, None));
    assert_eq!(page_config("garbage"), (None, None));
}

#[test]
fn firefox_session_files_decode_to_their_tabs() {
    // "mozLz40\0", size 37, then one LZ4 sequence of 37 literals (token 0xF0, 37-15=22).
    let json = br#"{"windows":[{"tabs":[{"entries":[]}]}]}"#;
    assert_eq!(json.len(), 39);
    let mut file = b"mozLz40\0".to_vec();
    file.extend_from_slice(&(json.len() as u32).to_le_bytes());
    file.push(0xF0);
    file.push((json.len() - 15) as u8);
    file.extend_from_slice(json);
    assert_eq!(mozlz4(&file).as_deref(), Some(&json[..]));
    // A back-reference: "abcabcabc" as 3 literals then a 6-byte match at offset 3.
    let mut rep = b"mozLz40\0".to_vec();
    rep.extend_from_slice(&9u32.to_le_bytes());
    rep.extend_from_slice(&[0x32, b'a', b'b', b'c', 3, 0]);
    assert_eq!(mozlz4(&rep).as_deref(), Some(&b"abcabcabc"[..]));
    assert!(mozlz4(b"not a session").is_none());

    let session = json!({"windows": [{"tabs": [
        {"index": 2, "entries": [{"url": "https://accounts.google.com/"}, {"url": "https://music.youtube.com/"}]},
        {"entries": [{"url": "about:blank"}]},
    ]}]});
    assert_eq!(
        firefox_tab_urls(&session),
        ["https://music.youtube.com/", "about:blank"]
    );
}

#[test]
fn only_music_youtube_counts_as_arrived() {
    assert!(is_music("https://music.youtube.com/"));
    assert!(is_music("https://MUSIC.youtube.com/library"));
    assert!(!is_music(
        "https://accounts.google.com/?continue=https://music.youtube.com"
    ));
    assert!(!is_music("https://music.youtube.com.evil.example/"));
}

#[test]
fn firefox_profiles_skip_first_run_pages() {
    let prefs = firefox_prefs();
    assert!(prefs.contains("user_pref(\"browser.aboutwelcome.enabled\", false);"));
    assert!(prefs
        .lines()
        .all(|l| l.starts_with("user_pref(") && l.ends_with(");")));
}

// Flatpak is Linux-only and `home()` reads `HOME`, which Windows doesn't set.
#[cfg(unix)]
#[test]
fn flatpak_profiles_live_in_the_apps_own_folder() {
    let b = Browser {
        name: "Zen",
        engine: Engine::Firefox,
        program: "/usr/bin/flatpak".into(),
        prefix: vec!["run".into(), "app.zen_browser.zen".into()],
        flatpak: Some("app.zen_browser.zen"),
    };
    let dir = profile_dir(&b, Path::new("/data"));
    assert!(dir.ends_with(".var/app/app.zen_browser.zen/data/mosaic-youtube-signin-firefox"));
    let native = Browser {
        flatpak: None,
        prefix: Vec::new(),
        ..b
    };
    assert_eq!(
        profile_dir(&native, Path::new("/data")),
        Path::new("/data/youtube-signin-firefox")
    );
}
