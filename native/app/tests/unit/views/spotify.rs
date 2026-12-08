use super::*;

#[test]
fn follower_counts_are_compacted_like_the_js() {
    assert_eq!(compact(0), "0");
    assert_eq!(compact(950), "950");
    assert_eq!(compact(12_400), "12K");
    assert_eq!(compact(1_500_000), "1.5M");
}

#[test]
fn route_keys_are_unique_per_page() {
    assert_ne!(
        Route::Artist("a".into()).key(),
        Route::Album("a".into()).key()
    );
    assert_ne!(
        Route::Playlist("a".into()).key(),
        Route::Album("a".into()).key()
    );
    assert_eq!(Route::Home.key(), "home");
}

#[test]
fn lengths_read_like_spotify() {
    let t = |ms: u64| {
        let mut t: Track = serde_json::from_value(serde_json::json!({
            "id": "sp:x", "source": "spotify", "title": "t", "artist": "a"
        }))
        .unwrap();
        t.duration = ms;
        t
    };
    assert_eq!(total_length(&[t(125_000), t(60_000)]), "3 min 5 sec");
    assert_eq!(total_length(&[t(3_900_000)]), "1 hr 5 min");
    assert_eq!(songs(1), "1 song");
}
