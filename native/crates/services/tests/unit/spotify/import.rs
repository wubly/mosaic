use super::super::embed::RemoteTrack;
use super::*;

fn list(n: usize, via: &'static str, cover: &str) -> Imported {
    Imported {
        via,
        name: "n".into(),
        owner: String::new(),
        cover: cover.into(),
        tracks: (0..n)
            .map(|i| RemoteTrack {
                title: format!("t{i}"),
                artist: "a".into(),
                duration: 1,
            })
            .collect(),
    }
}

#[test]
fn short_embed_wins() {
    assert_eq!(
        choose(Some(list(40, "embed", "")), None)
            .unwrap()
            .tracks
            .len(),
        40
    );
    assert_eq!(
        choose(Some(list(40, "embed", "")), Some(Ok(list(300, "api", ""))))
            .unwrap()
            .via,
        "embed"
    );
}

#[test]
fn full_embed_defers_to_a_longer_api_list_and_keeps_the_embed_cover() {
    let got = choose(
        Some(list(100, "embed", "cover-e")),
        Some(Ok(list(250, "api", "cover-a"))),
    )
    .unwrap();
    assert_eq!(
        (got.tracks.len(), got.via, got.cover.as_str()),
        (250, "api", "cover-e")
    );
}

#[test]
fn full_embed_stays_when_the_api_is_missing_or_failed() {
    assert_eq!(
        choose(Some(list(100, "embed", "")), None)
            .unwrap()
            .tracks
            .len(),
        100
    );
    assert_eq!(
        choose(Some(list(100, "embed", "")), Some(Err(())))
            .unwrap()
            .via,
        "embed"
    );
}

#[test]
fn api_is_used_when_the_embed_fails_and_nothing_otherwise() {
    assert_eq!(
        choose(None, Some(Ok(list(7, "api", "")))).unwrap().via,
        "api"
    );
    assert!(choose(None, None).is_none());
    assert!(choose(None, Some(Err(()))).is_none());
    assert!(choose(None, Some(Ok(list(0, "api", "")))).is_none());
}
