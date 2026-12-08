use super::*;

fn runs(parts: &[&str]) -> Value {
    json!(parts.iter().map(|t| json!({"text": t})).collect::<Vec<_>>())
}

fn item(id: &str, title: &str, sub: &[&str]) -> Value {
    json!({"musicResponsiveListItemRenderer": {
        "playlistItemData": {"videoId": id},
        "flexColumns": [
            {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": title}]}}},
            {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs(sub)}}},
        ],
        "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [
            {"url": "https://lh3.googleusercontent.com/abc=w60-h60-l90-rj"},
            {"url": "https://lh3.googleusercontent.com/abc=w120-h120-l90-rj"},
        ]}}},
    }})
}

#[test]
fn music_search_hits_become_tracks_with_artist_and_album() {
    let response = json!({"contents": [
        item("sWcLccMuCA8", "Xtal", &["Aphex Twin", " • ", "Selected Ambient Works 85-92", " • ", "4:54"]),
        item("q6sQeUkyWPc", "Evil at Play", &["Steven Jeffries", ", ", "Mary Carewe", " & ", "Donald Greig", " • ", "Glistens", " • ", "1:09"]),
        item("sWcLccMuCA8", "Xtal again", &["Aphex Twin", " • ", "4:54"]),
        item("noLengthxxx", "Nope", &["Someone", " • ", "Album"]),
        item("singleXXXXX", "Single", &["Solo", " • ", "2:00"]),
    ]});
    let tracks = parse_search(&response);
    assert_eq!(tracks.len(), 4, "a row without a length is still a song");
    assert_eq!(tracks[0].id.key(), "yt:sWcLccMuCA8");
    assert_eq!(tracks[0].artist, "Aphex Twin");
    assert_eq!(tracks[0].album, "Selected Ambient Works 85-92");
    assert_eq!(tracks[0].duration, 294_000);
    assert_eq!(
        tracks[0].artwork,
        "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj"
    );
    assert_eq!(
        tracks[1].artist,
        "Steven Jeffries, Mary Carewe & Donald Greig"
    );
    assert_eq!(tracks[1].album, "Glistens");
    assert_eq!(tracks[2].album, "", "a two-part subtitle has no album");
    assert_eq!(tracks[2].id.key(), "yt:noLengthxxx");
    assert_eq!(tracks[2].duration, 0);
    assert_eq!(tracks[3].duration, 120_000);
}

fn panel(id: &str, sub: &[&str], length: &str) -> Value {
    json!({"playlistPanelVideoRenderer": {
        "videoId": id,
        "title": {"runs": [{"text": "Flim"}]},
        "longBylineText": {"runs": runs(sub)},
        "lengthText": {"runs": [{"text": length}]},
        "thumbnail": {"thumbnails": [{"url": "https://lh3.googleusercontent.com/x=w544-h544-l90-rj"}]},
    }})
}

#[test]
fn radio_queue_parses_and_does_not_mistake_views_for_an_album() {
    let response = json!({"tabs": [{"content": {"contents": [
        panel("-yNHlKAzyVA", &["Aphex Twin", " • ", "Come To Daddy", " • ", "1997"], "2:58"),
        panel("viewsvideo1", &["Some Channel", " • ", "5.5M views", " • ", "2010"], "3:00"),
        panel("-yNHlKAzyVA", &["dup", " • ", "x", " • ", "1"], "1:00"),
        panel("nolengthxxx", &["A", " • ", "B", " • ", "C"], "LIVE"),
    ]}}]});
    let tracks = parse_queue(&response);
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0].album, "Come To Daddy");
    assert_eq!(tracks[0].duration, 178_000);
    assert_eq!(tracks[1].artist, "Some Channel");
    assert_eq!(tracks[1].album, "");
}

fn song(id: &str, title: &str, artist: &str, secs: u64) -> Track {
    let mut t = youtube_track(id, title.into(), artist, secs * 1000, "", "");
    t.video_id = Some(id.into());
    t
}

#[test]
fn a_song_gets_the_artists_own_video_of_about_the_same_length() {
    let track = song("atvAtvAtvAt", "Around the World", "Daft Punk", 429);
    let wrong_length = song("shortEdit00", "Around the World (Live)", "Daft Punk", 238);
    let lyric = song(
        "lyricVideo1",
        "Daft Punk - Around the World (Lyrics)",
        "Some Fan",
        429,
    );
    let cover = song("cover000000", "Around the World (cover)", "Other Band", 430);
    let exact = song("exactMatch1", "Around the World", "Daft Punk", 424);
    assert_eq!(
        pick_video(&track, &[wrong_length, lyric, cover, exact])
            .unwrap()
            .video_id
            .as_deref(),
        Some("exactMatch1"),
        "only the artist's own upload of about the same length qualifies"
    );
}

#[test]
fn an_exactly_titled_upload_by_the_artist_counts_at_any_length() {
    let track = song("atvAtvAtvAt", "Around the World", "Daft Punk", 429);
    let video = song("K0HSD_i2DvA", "Around the World", "Daft Punk", 242);
    let remix = song(
        "remix000000",
        "Around the World (Westend Extended Remix)",
        "Daft Punk",
        304,
    );
    assert_eq!(
        pick_video(&track, &[remix.clone(), video])
            .unwrap()
            .video_id
            .as_deref(),
        Some("K0HSD_i2DvA")
    );
    assert!(pick_video(&track, &[remix]).is_none());
}

#[test]
fn an_official_video_counts_even_at_another_length() {
    let track = song("atvAtvAtvAt", "Around the World", "Daft Punk", 429);
    let radio_edit = song(
        "officialVid",
        "Around the World (Official Music Video)",
        "Daft Punk",
        238,
    );
    let live = song("live0000000", "Around the World (Live)", "Daft Punk", 238);
    assert_eq!(
        pick_video(&track, &[live.clone(), radio_edit])
            .unwrap()
            .video_id
            .as_deref(),
        Some("officialVid")
    );
    assert!(
        pick_video(&track, &[live]).is_none(),
        "a live take isn't it"
    );
}

#[test]
fn vevo_style_channels_match_and_fan_uploads_and_the_song_itself_do_not() {
    let track = song("atvAtvAtvAt", "Xtal", "Aphex Twin", 294);
    let fan = song("fanUpload000", "Aphex Twin - Xtal (HQ)", "pigsfood27", 295);
    let itself = song("atvAtvAtvAt", "Xtal", "Aphex Twin", 294);
    assert!(pick_video(&track, &[fan, itself]).is_none());
    let rick = song("rickAtvAtvA", "Never Gonna Give You Up", "Rick Astley", 213);
    let vevo = song(
        "dQw4w9WgXcQ",
        "Never Gonna Give You Up",
        "RickAstleyVEVO",
        213,
    );
    assert_eq!(
        pick_video(&rick, &[vevo]).unwrap().video_id.as_deref(),
        Some("dQw4w9WgXcQ")
    );
    assert!(pick_video(&track, &[]).is_none());
}

#[test]
fn titles_match_on_whole_words_and_the_lead_artist_leads() {
    assert!(has_words("daft punk around the world", "around the world"));
    assert!(!has_words("a party tonight", "art"));
    assert!(!has_words("anything", ""));
    assert_eq!(
        lead_artist("Steven Jeffries, Mary Carewe & Donald Greig"),
        "Steven Jeffries"
    );
    assert_eq!(lead_artist("Aphex Twin"), "Aphex Twin");
}

#[test]
fn the_requested_items_video_type_is_found() {
    let atv = json!({"contents": {"x": [{"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}, {"musicVideoType": "MUSIC_VIDEO_TYPE_OMV"}]}});
    assert_eq!(video_type(&atv), Some("MUSIC_VIDEO_TYPE_ATV"));
    assert_eq!(video_type(&json!({"a": 1})), None);
}

#[test]
fn art_urls_are_resized_and_other_urls_left_alone() {
    assert_eq!(
        sized("https://g/x=w60-h60-l90-rj", 544),
        "https://g/x=w544-h544-l90-rj"
    );
    assert_eq!(
        sized("https://i.ytimg.com/vi/id/hq.jpg", 544),
        "https://i.ytimg.com/vi/id/hq.jpg"
    );
}

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn merged(slug: &str) -> Vec<Track> {
    merge_search(
        &fixture(&format!("ytm_search_{slug}_all")),
        &fixture(&format!("ytm_search_{slug}_songs")),
    )
}

#[test]
fn the_top_result_card_is_the_first_hit() {
    let tracks = parse_search(&fixture("ytm_search_the_weeknd_blinding_lights_all"));
    assert_eq!(tracks[0].video_id.as_deref(), Some("4NRXx6U8ABQ"));
    assert_eq!(tracks[0].title, "Blinding Lights (Official Video)");
    assert_eq!(tracks[0].artist, "The Weeknd");
    assert_eq!(tracks[0].duration, 263_000);
    assert!(!tracks[0].artwork.is_empty());
}

#[test]
fn a_song_card_has_its_artist_and_length() {
    let (kind, card, _) = parse_card(&fixture("ytm_search_xtal_all")).unwrap();
    assert_eq!(kind, Kind::Song);
    assert_eq!(card.video_id.as_deref(), Some("sWcLccMuCA8"));
    assert_eq!(card.artist, "Aphex Twin");
    assert_eq!(card.duration, 294_000);
}

#[test]
fn unfiltered_song_rows_without_a_length_are_kept() {
    let tracks = parse_search(&fixture("ytm_search_blinding_lights_all"));
    let song = tracks
        .iter()
        .find(|t| t.video_id.as_deref() == Some("H64a2ggVIWc"))
        .expect("the studio song row");
    assert_eq!((song.artist.as_str(), song.duration), ("The Weeknd", 0));
    assert!(
        tracks.iter().all(|t| !t.title.contains("MIX IT UP")),
        "episodes are not music"
    );
}

#[test]
fn searching_artist_and_title_puts_the_top_result_first() {
    // The "Songs" search alone returns covers here and not the song at all.
    let songs = fixture("ytm_search_the_weeknd_blinding_lights_songs");
    assert!(parse_search(&songs)
        .iter()
        .all(|t| t.video_id.as_deref() != Some("4NRXx6U8ABQ")));
    let tracks = merged("the_weeknd_blinding_lights");
    assert_eq!(tracks[0].video_id.as_deref(), Some("4NRXx6U8ABQ"));
    assert!(tracks.len() > 5);
}

#[test]
fn the_studio_song_goes_before_its_music_video() {
    for (slug, song) in [
        ("blinding_lights", "H64a2ggVIWc"),
        ("not_like_us", "phLb_SoPBlA"),
        ("bohemian_rhapsody", "BSTsnWoslP4"),
        ("xtal", "sWcLccMuCA8"),
    ] {
        let tracks = merged(slug);
        assert_eq!(tracks[0].video_id.as_deref(), Some(song), "{slug}");
        let mut ids: Vec<_> = tracks.iter().map(|t| t.video_id.clone()).collect();
        let all = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all, "{slug}: each video once");
    }
    // The Songs search missed the studio song in this capture: only the unfiltered search
    // had it, without a length. The music video comes right after it.
    let tracks = merged("blinding_lights");
    assert_eq!(tracks[0].duration, 0);
    assert_eq!(tracks[1].video_id.as_deref(), Some("4NRXx6U8ABQ"));
}

#[test]
fn one_failed_search_still_gives_the_other_ones_hits() {
    let songs = fixture("ytm_search_xtal_songs");
    assert_eq!(
        merge_search(&Value::Null, &songs)[0].video_id.as_deref(),
        Some("sWcLccMuCA8")
    );
    let all = fixture("ytm_search_xtal_all");
    assert_eq!(
        merge_search(&all, &Value::Null)[0].video_id.as_deref(),
        Some("sWcLccMuCA8")
    );
}

#[test]
fn counts_read_with_suffixes_and_separators() {
    for (text, want) in [
        ("3.7B plays", Some(3_700_000_000)),
        ("21K views", Some(21_000)),
        ("2.8M plays", Some(2_800_000)),
        ("993 plays", Some(993)),
        ("1,234 views", Some(1234)),
        ("1,234,567 views", Some(1_234_567)),
        ("1 234 views", Some(1234)),
        ("1,2 mln", Some(1_200_000)),
        ("1.2M", Some(1_200_000)),
        ("1 play", Some(1)),
        ("248M monthly audience", None),
        ("3:52", None),
        ("Song", None),
        ("", None),
    ] {
        assert_eq!(parse_count(text), want, "{text}");
    }
}

#[test]
fn rows_and_cards_carry_their_counts() {
    let counted = merge_search_counted(
        &fixture("ytm_search_blinding_lights_all"),
        &fixture("ytm_search_blinding_lights_songs"),
    );
    let plays = |id: &str| {
        counted
            .iter()
            .find(|(t, _)| t.video_id.as_deref() == Some(id))
            .map(|(_, p)| *p)
    };
    assert_eq!(plays("H64a2ggVIWc"), Some(3_700_000_000));
    assert_eq!(plays("4NRXx6U8ABQ"), Some(1_000_000_000));
}

#[test]
fn the_original_ranks_first_once_play_counts_count() {
    for (slug, query, artist) in [
        ("blinding_lights", "blinding lights", "The Weeknd"),
        ("bohemian_rhapsody", "bohemian rhapsody", "Queen"),
        ("not_like_us", "not like us", "Kendrick Lamar"),
        ("xtal", "xtal", "Aphex Twin"),
    ] {
        let (tracks, plays): (Vec<_>, Vec<_>) = merge_search_counted(
            &fixture(&format!("ytm_search_{slug}_all")),
            &fixture(&format!("ytm_search_{slug}_songs")),
        )
        .into_iter()
        .unzip();
        // Even with a cover in front of it, as the services' own order sometimes has it.
        let mut order: Vec<usize> = (0..tracks.len()).collect();
        let best = (0..tracks.len()).max_by_key(|&i| plays[i]).unwrap();
        order.retain(|&i| i != best);
        order.insert(1.min(order.len()), best);
        let skewed = crate::ranking::refine(
            query,
            order.iter().map(|&i| tracks[i].clone()).collect(),
            &order.iter().map(|&i| plays[i]).collect::<Vec<_>>(),
            &[],
            3.0,
            30,
        );
        assert_eq!(
            skewed[0].artist, artist,
            "{slug} skewed: {:?}",
            skewed[0].title
        );
        let refined = crate::ranking::refine(query, tracks, &plays, &[], 3.0, 30);
        assert_eq!(refined[0].artist, artist, "{slug}: {:?}", refined[0].title);
    }
}

#[test]
fn suggestions_are_queries_then_what_they_jump_to() {
    let found = parse_suggestions(&fixture("ytm_suggestions_aphex"));
    assert_eq!(found[0].text, "aphex twin");
    assert_eq!(found[0].kind, SuggestionKind::Query);
    assert!(found[0].video_id.is_none() && found[0].browse_id.is_none());
    let artist = found
        .iter()
        .find(|s| s.kind == SuggestionKind::Artist)
        .unwrap();
    assert_eq!(artist.text, "Aphex Twin");
    assert_eq!(
        artist.browse_id.as_deref(),
        Some("UCWmnkYUzoOiOztmPBhIlZjg")
    );
    assert!(artist.thumb.starts_with("https://"));
    let song = found
        .iter()
        .find(|s| s.kind == SuggestionKind::Song)
        .unwrap();
    assert!(song.video_id.is_some() && !song.subtitle.contains("plays"));
    let video = found
        .iter()
        .find(|s| s.kind == SuggestionKind::Video)
        .unwrap();
    assert!(video.video_id.is_some() && video.subtitle.is_empty());
    assert!(found.iter().all(|s| !s.text.is_empty()));

    let kendrick = parse_suggestions(&fixture("ytm_suggestions_kendrick"));
    let video = kendrick
        .iter()
        .find(|s| s.video_id.as_deref() == Some("H58vbez_m4E"))
        .unwrap();
    assert_eq!(video.text, "Not Like Us");
    assert_eq!(video.subtitle, "Kendrick Lamar");
}
