use super::*;

fn response() -> Value {
    json!({
        "playabilityStatus": {"status": "OK"},
        "streamingData": {
            "expiresInSeconds": "21540",
            "adaptiveFormats": [
                {"itag": 137, "mimeType": "video/mp4; codecs=\"avc1\"", "bitrate": 4_000_000, "url": "https://v/137"},
                {"itag": 139, "mimeType": "audio/mp4; codecs=\"mp4a.40.5\"", "bitrate": 50_152, "url": "https://v/139"},
                {"itag": 140, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 130_677, "url": "https://v/140"},
                {"itag": 251, "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 136_544, "url": "https://v/251"},
                {"itag": 141, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 256_000, "url": "https://v/141-drc", "isDrc": true},
                {"itag": 140, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 130_000, "url": "https://v/dub",
                 "audioTrack": {"audioIsDefault": false}},
                {"itag": 142, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 999_000, "signatureCipher": "s=x"},
            ]
        }
    })
}

#[test]
fn picks_the_best_opus_stream_and_skips_video_drc_dubs_and_ciphers() {
    let p = pick_audio(&response()).expect("a format");
    assert_eq!(p.url, "https://v/251");
    assert_eq!(p.expires_in, 21540);
}

#[test]
fn falls_back_to_aac_when_there_is_no_opus() {
    let mut r = response();
    r["streamingData"]["adaptiveFormats"]
        .as_array_mut()
        .unwrap()
        .retain(|f| !f["mimeType"].as_str().unwrap().starts_with("audio/webm"));
    assert_eq!(pick_audio(&r).unwrap().url, "https://v/140");
}

#[test]
fn picks_the_tallest_h264_video_up_to_720p() {
    let r = json!({"streamingData": {"expiresInSeconds": "100", "adaptiveFormats": [
        {"mimeType": "video/mp4; codecs=\"avc1.640028\"", "width": 1920, "height": 1080, "fps": 30, "bitrate": 4_000_000, "url": "https://v/137"},
        {"mimeType": "video/mp4; codecs=\"avc1.4d401f\"", "width": 1280, "height": 720, "fps": 30, "bitrate": 2_000_000, "url": "https://v/136"},
        {"mimeType": "video/mp4; codecs=\"avc1.4d401e\"", "width": 854, "height": 480, "fps": 30, "bitrate": 1_000_000, "url": "https://v/135"},
        {"mimeType": "video/webm; codecs=\"vp9\"", "width": 1280, "height": 720, "fps": 60, "bitrate": 3_000_000, "url": "https://v/302"},
        {"mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 136_544, "url": "https://v/251"},
    ]}});
    let v = pick_video(&r).expect("a format");
    assert_eq!(v.url, "https://v/136");
    assert_eq!((v.width, v.height, v.fps), (1280, 720, 30));
    let only_big = json!({"streamingData": {"adaptiveFormats": [
        {"mimeType": "video/mp4; codecs=\"avc1\"", "width": 1920, "height": 1080, "url": "https://v/137"}]}});
    assert!(pick_video(&only_big).is_none());
}

#[test]
fn no_audio_formats_means_no_pick() {
    assert!(pick_audio(&json!({"playabilityStatus": {"status": "OK"}})).is_none());
}

#[test]
fn refusals_read_as_messages() {
    let bot = json!({"playabilityStatus": {"status": "LOGIN_REQUIRED", "reason": "Sign in to confirm you're not a bot"}});
    assert_eq!(
        refusal(&bot),
        "YouTube blocked playback in Mosaic with a bot check. Try opening the track on YouTube."
    );
    let gone =
        json!({"playabilityStatus": {"status": "UNPLAYABLE", "reason": "Video unavailable"}});
    assert_eq!(refusal(&gone), "YouTube: Video unavailable");
    assert_eq!(refusal(&json!({})), "YouTube couldn't provide this video");
}

fn renderer(id: &str, length: Option<&str>) -> Value {
    let mut v = json!({
        "videoId": id,
        "title": {"runs": [{"text": "Xtal"}, {"text": " (HQ)"}]},
        "ownerText": {"runs": [{"text": "Aphex Twin - Topic"}]},
        "thumbnail": {"thumbnails": [{"url": "https://i/small"}, {"url": "https://i/big"}]},
    });
    if let Some(l) = length {
        v["lengthText"] = json!({"simpleText": l});
    }
    v
}

#[test]
fn search_results_become_tracks() {
    let response = json!({"contents": {"sections": [
        {"itemSectionRenderer": {"contents": [
            {"videoRenderer": renderer("2tOutF8B3f8", Some("4:55"))},
            {"videoRenderer": renderer("lpmUtiSRT1A", Some("1:27:57"))},
            {"videoRenderer": renderer("2tOutF8B3f8", Some("4:55"))},
            {"videoRenderer": renderer("LIVEstream1", None)},
            {"videoRenderer": renderer("bad", Some("1:00"))},
            {"shelfRenderer": {"content": {"videoRenderer": renderer("shelfVideo1", Some("0:30"))}}},
        ]}}
    ]}});
    let tracks = parse_search(&response);
    let ids: Vec<String> = tracks.iter().map(|t| t.id.key()).collect();
    assert_eq!(ids, ["yt:2tOutF8B3f8", "yt:lpmUtiSRT1A", "yt:shelfVideo1"]);
    assert_eq!(tracks[0].title, "Xtal (HQ)");
    assert_eq!(tracks[0].artist, "Aphex Twin");
    assert_eq!(tracks[0].duration, 295_000);
    assert_eq!(tracks[1].duration, 5_277_000);
    assert_eq!(tracks[0].artwork, "https://i/big");
    assert_eq!(tracks[0].video_id.as_deref(), Some("2tOutF8B3f8"));
}

#[test]
fn clock_text_reads_as_seconds() {
    assert_eq!(clock_seconds("4:02"), Some(242));
    assert_eq!(clock_seconds("1:27:57"), Some(5277));
    assert_eq!(clock_seconds("LIVE"), None);
    assert_eq!(clock_seconds(""), None);
}

#[test]
fn only_the_bot_refusal_counts_as_a_bot_check() {
    let bot = json!({"playabilityStatus": {"status": "LOGIN_REQUIRED", "reason": "Sign in to confirm you’re not a bot"}});
    assert!(is_bot_check(&bot));
    let nested = json!({"playabilityStatus": {
        "status": "LOGIN_REQUIRED",
        "reason": "",
        "errorScreen": {"playerErrorMessageRenderer": {"reason": {"runs": [
            {"text": "Sign in to confirm "}, {"text": "you’re not a bot"}
        ]}}}
    }});
    assert!(is_bot_check(&nested));
    assert_eq!(refusal(&nested), refusal(&bot));
    let age = json!({"playabilityStatus": {"status": "LOGIN_REQUIRED", "reason": "Sign in to confirm your age"}});
    assert!(!is_bot_check(&age));
    assert!(refusal(&age).contains("confirm your age"));
    assert!(!is_bot_check(
        &json!({"playabilityStatus": {"status": "UNPLAYABLE", "reason": "not a bot"}})
    ));
}

#[test]
fn video_ids_are_checked() {
    assert!(valid_video_id("dQw4w9WgXcQ"));
    assert!(!valid_video_id("short"));
    assert!(!valid_video_id("dQw4w9WgXc/"));
}
