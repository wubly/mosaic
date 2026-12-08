use super::*;

fn hit(title: &str, artist: &str, secs: u64, plays: u64) -> Hit {
    Hit {
        title: title.into(),
        artist: artist.into(),
        duration_ms: secs * 1000,
        plays,
        verified: false,
    }
}

fn titles(query: &str, hits: &[Hit]) -> Vec<String> {
    order(query, hits, 1.5)
        .into_iter()
        .map(|i| hits[i].title.clone())
        .collect()
}

#[test]
fn titles_lose_their_video_tags_and_keep_their_versions() {
    assert_eq!(tidy_title("Creep (Official Video)"), "Creep");
    assert_eq!(tidy_title("Creep [Lyrics] (HD)"), "Creep");
    assert_eq!(
        tidy_title("Strobe (Club Edit) [Free Download]"),
        "Strobe (Club Edit)"
    );
    assert_eq!(tidy_title("Creep - Acoustic"), "Creep - Acoustic");
    assert_eq!(tidy_title("(Official)"), "(Official)");
    assert_eq!(tidy_title("Blinding Lights (128k).mp3"), "Blinding Lights");
    assert_eq!(tidy_title("Creep (original).mp3"), "Creep (original)");
}

#[test]
fn artist_dash_title_splits_when_it_reads_like_a_name() {
    assert_eq!(
        split_artist("Radiohead - Creep", "radioheadVEVO"),
        Some(("Radiohead".into(), "Creep".into()))
    );
    assert_eq!(
        split_artist("Some Label Guy - Night Drive", "xX_uploader_Xx"),
        Some(("Some Label Guy".into(), "Night Drive".into()))
    );
    // A version note after the dash is not a title.
    assert_eq!(split_artist("Creep - Live at Glastonbury", "Fan"), None);
    assert_eq!(split_artist("A - B - C", "x"), None);
    assert_eq!(split_artist("Berserk x Creep - Radiohead", "Berserk"), None);
    assert_eq!(split_artist("No dash here", "x"), None);
}

#[test]
fn the_song_you_typed_comes_before_remixes_and_covers() {
    let hits = [
        hit("Creep (Skrillex Remix)", "dj", 200, 9_000_000),
        hit("Creep (cover)", "someone", 210, 50_000),
        hit("Creep", "Radiohead", 238, 80_000_000),
        hit("Creeping Death", "Metallica", 400, 1_000_000),
    ];
    let out = titles("radiohead creep", &hits);
    assert_eq!(out[0], "Creep");
    assert!(out.iter().position(|t| t == "Creeping Death").is_none() || out.len() == 4);
}

#[test]
fn mixes_sets_and_previews_are_dropped() {
    let hits = [
        hit("Night Drive", "Artist", 215, 100),
        hit("Night Drive (1 hour loop)", "Artist", 3600, 100),
        hit("Night Drive snippet", "Artist", 12, 100),
        hit("Night Drive nightcore", "Artist", 180, 100),
    ];
    assert_eq!(titles("night drive", &hits), ["Night Drive"]);
}

#[test]
fn asking_for_a_remix_keeps_remixes() {
    let hits = [
        hit("Strobe", "deadmau5", 600, 100),
        hit("Strobe (Club Edit)", "deadmau5", 400, 100),
        hit("Strobe (Remix)", "someone", 300, 100),
    ];
    let out = titles("strobe remix", &hits);
    assert_eq!(out[0], "Strobe (Remix)");
}

#[test]
fn duplicates_collapse_to_the_better_upload() {
    let hits = [
        hit("Midnight City", "random upload", 244, 10),
        hit("Midnight City", "M83", 244, 90_000_000),
        hit("Midnight City", "Other Artist", 301, 5),
    ];
    let out = order("midnight city", &hits, 1.5);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0], 1);
}

#[test]
fn unrelated_results_only_show_when_nothing_matches() {
    let hits = [
        hit("Completely Different", "Nobody", 200, 5),
        hit("Creep", "Radiohead", 238, 5),
    ];
    assert_eq!(titles("creep", &hits), ["Creep"]);
    let none = [hit("Completely Different", "Nobody", 200, 5)];
    assert_eq!(titles("zzz", &none), ["Completely Different"]);
}

#[test]
fn a_half_typed_last_word_still_matches() {
    let hits = [
        hit("Creep", "Radiohead", 238, 5),
        hit("Karma Police", "Radiohead", 260, 5),
    ];
    assert_eq!(titles("radiohead cre", &hits)[0], "Creep");
}

#[test]
fn the_services_own_order_counts_when_trusted() {
    let hits = [hit("Song A", "x", 200, 0), hit("Song B", "x", 200, 0)];
    assert_eq!(order("song", &hits, 3.0), [0, 1]);
}
