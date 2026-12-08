use super::*;

#[test]
fn the_radio_answer_names_its_playlist() {
    let v = json!({ "mediaItems": [{ "uri": "spotify:playlist:37i9dQZF1E8abc" }] });
    assert_eq!(
        radio_playlist(&v).as_deref(),
        Some("spotify:playlist:37i9dQZF1E8abc")
    );
    assert_eq!(radio_playlist(&json!({ "mediaItems": [] })), None);
    assert_eq!(radio_playlist(&json!({})), None);
}

#[test]
fn only_a_bearer_token_line_counts() {
    let line = json!({
        "event": "token",
        "authorization": "Bearer abc",
        "client_token": "ct",
        "signed_in": true,
    });
    let t = token_from(&line).expect("a token");
    assert_eq!(t.client_token.as_deref(), Some("ct"));
    assert!(t.signed_in);
    assert!(token_from(&json!({ "event": "token", "authorization": "abc" })).is_none());
    assert!(token_from(&json!({ "event": "cancelled" })).is_none());
}
