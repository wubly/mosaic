use super::*;

#[test]
fn pkce_challenge_matches_the_rfc_vector() {
    assert_eq!(
        challenge_for("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn authorize_url_carries_the_pkce_parameters_and_playback_scopes() {
    let url = authorize_url("cid", "chal", "st");
    assert!(url.starts_with("https://accounts.spotify.com/authorize?"));
    assert!(
        url.contains("client_id=cid")
            && url.contains("code_challenge=chal")
            && url.contains("state=st")
    );
    assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A8898%2Fcallback"));
    assert!(url.contains("streaming") && url.contains("user-modify-playback-state"));
    assert!(url.contains("playlist-read-private"));
}

#[test]
fn random_values_are_urlsafe_and_distinct() {
    let (a, b) = (random_b64(48), random_b64(48));
    assert_ne!(a, b);
    assert!(a
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
}

#[test]
fn a_profile_without_a_product_counts_as_premium() {
    let me = serde_json::json!({ "id": "u1", "display_name": "U" });
    assert!(
        profile_from(&me).premium,
        "Spotify no longer sends it to dev-mode apps"
    );
    let free = serde_json::json!({ "id": "u1", "product": "free" });
    assert!(!profile_from(&free).premium);
    assert!(profile_from(&serde_json::json!({ "product": "premium" })).premium);
}
