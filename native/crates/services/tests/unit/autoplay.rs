use super::*;

#[test]
fn jitter_keeps_runs_and_blend_slots_in_extras() {
    let mut rng = rand::rng();
    let out = jitter((0..20).collect::<Vec<_>>(), 5, &mut rng);
    for (i, run) in out.chunks(5).enumerate() {
        let mut sorted = run.to_vec();
        sorted.sort();
        assert_eq!(
            sorted,
            (i * 5..i * 5 + 5).collect::<Vec<_>>(),
            "stays in its run"
        );
    }
    assert_eq!(
        blend(vec![1, 2, 3, 4, 5, 6], vec![10, 20, 30], 3),
        [1, 2, 10, 3, 4, 5, 20, 6]
    );
    assert_eq!(blend(vec![1, 2], Vec::new(), 3), [1, 2]);
}
use mosaic_core::model::TrackId;

fn t(id: u64, title: &str, artist: &str) -> Track {
    Track {
        id: TrackId::Num(id),
        source: Source::SoundCloud,
        title: title.into(),
        artist: artist.into(),
        album: String::new(),
        artwork: String::new(),
        thumb: String::new(),
        duration: 200_000,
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
fn curate_drops_seeds_repeats_and_caps_artists() {
    let seeds = [t(1, "Get Lucky", "Daft Punk")];
    let list = vec![
        t(2, "Get Lucky (Radio Edit)", "Daft Punk"),
        t(3, "One More Time", "Daft Punk"),
        t(4, "Around the World", "Daft Punk"),
        t(5, "Digital Love", "Daft Punk"),
        t(6, "Midnight City", "M83"),
        t(6, "Midnight City", "M83"),
        t(7, "Midnight City", "M83 & Someone"),
    ];
    let got: Vec<_> = curate(&seeds, list, 10)
        .into_iter()
        .map(|t| t.title)
        .collect();
    assert_eq!(got, ["One More Time", "Around the World", "Midnight City"]);
}
