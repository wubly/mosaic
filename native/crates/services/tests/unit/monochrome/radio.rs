use super::*;
use mosaic_core::model::{Source, TrackId};

fn t(title: &str, artist: &str, secs: u64) -> Track {
    Track {
        id: TrackId::Str(format!("x:{title}")),
        source: Source::Monochrome,
        title: title.into(),
        artist: artist.into(),
        album: String::new(),
        artwork: String::new(),
        thumb: String::new(),
        duration: secs * 1000,
        permalink: None,
        streamable: true,
        folder: None,
        lrc_path: None,
        uri: None,
        artist_id: None,
        album_id: None,
        video_id: None,
        extra: Default::default(),
    }
}

#[test]
fn core_title_drops_brackets_and_features() {
    assert_eq!(
        core_title("Get Lucky (Radio Edit) [feat. Pharrell Williams and Nile Rodgers]"),
        "get lucky"
    );
    assert_eq!(core_title("Get Lucky feat. Pharrell Williams"), "get lucky");
    assert_eq!(core_title("(Untitled)"), "untitled");
}

#[test]
fn matches_same_song_across_services() {
    let ytm = t("One More Time", "Daft Punk", 320);
    let original = t("One More Time", "Daft Punk", 320);
    let edit = t("One More Time - Radio Edit", "Daft Punk", 235);
    let other = t("One More Time", "Britney Spears", 320);
    let list = [other, edit, original.clone()];
    let picked = best_match(&ytm, &list).unwrap();
    assert_eq!(picked.id, original.id);
}

#[test]
fn prefers_the_original_over_a_remix() {
    let wanted = t("Midnight City", "M83", 244);
    let remix = t("Midnight City (Eric Prydz Remix)", "M83", 244);
    let original = t("Midnight City", "M83", 250);
    let list = [remix, original.clone()];
    let picked = best_match(&wanted, &list).unwrap();
    assert_eq!(picked.id, original.id);
}

#[test]
fn credits_match_any_listed_artist() {
    let wanted = t("Get Lucky", "Daft Punk, Pharrell Williams", 248);
    let hit = t(
        "Get Lucky",
        "Daft Punk & Pharrell Williams & Nile Rodgers",
        248,
    );
    assert!(match_score(&wanted, &hit).is_some());
    assert!(match_score(&wanted, &t("Get Lucky", "Daft Punk", 400)).is_none());
}
