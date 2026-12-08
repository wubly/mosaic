use super::*;

#[test]
fn pkce_challenge_matches_the_rfc_vector() {
    assert_eq!(
        challenge_for("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn sapisid_hash_matches_a_known_vector() {
    // sha1("1700000000 abc123 https://music.youtube.com"), checked with sha1sum.
    assert_eq!(
        sapisid_hash(1_700_000_000, "abc123", MUSIC_ORIGIN),
        "SAPISIDHASH 1700000000_597a8411c1c01f9c14cea84b6ec377b76d93be6e"
    );
}

#[test]
fn cookies_are_normalized_and_the_sapisid_found() {
    let c = normalize_cookies("Cookie: SID=1; SAPISID=abc/def;\r\n__Secure-3PAPISID=zzz ; junk");
    assert_eq!(c, "SID=1; SAPISID=abc/def; __Secure-3PAPISID=zzz; SOCS=CAI");
    assert_eq!(sapisid_of(&c), Some("abc/def"));
    let only3p = normalize_cookies("__Secure-3PAPISID=zzz; SOCS=X");
    assert_eq!(sapisid_of(&only3p), Some("zzz"));
    assert!(only3p.ends_with("SOCS=X"));
    assert_eq!(sapisid_of("SID=1"), None);
    assert_eq!(sapisid_of("SAPISID="), None);
}

#[test]
fn auth_headers_carry_the_signature_and_cookies() {
    let h = Services::yt_auth_headers("SID=1; SAPISID=abc").unwrap();
    let get = |n: &str| h.iter().find(|(k, _)| *k == n).unwrap().1.clone();
    assert!(get("Authorization").starts_with("SAPISIDHASH "));
    assert_eq!(get("Cookie"), "SID=1; SAPISID=abc");
    assert_eq!(get("X-Origin"), "https://music.youtube.com");
    assert!(Services::yt_auth_headers("SID=1").is_err());
}

#[test]
fn account_menu_parses_name_handle_and_photo() {
    let fixture = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/yt_library_account_menu.json"
    ));
    let account = parse_account(&serde_json::from_str(fixture).unwrap()).unwrap();
    assert_eq!(account.name, "Ada Lovelace");
    assert_eq!(account.email_or_handle, "@adalovelace");
    assert!(account.photo.ends_with("=s88-c-k-c0x00ffffff-no-rj"));
    assert_eq!(parse_account(&json!({"actions": []})), None);
}

#[test]
fn authorize_url_is_read_only_and_offline() {
    let url = authorize_url("cid", "chal", "st");
    assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
    assert!(url.contains("client_id=cid") && url.contains("code_challenge=chal"));
    assert!(url.contains("scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.readonly"));
    assert!(url.contains("access_type=offline") && url.contains("prompt=consent"));
    assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A8899%2Fcallback"));
}
