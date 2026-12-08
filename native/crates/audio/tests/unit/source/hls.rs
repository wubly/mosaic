use super::*;

const PLAYLIST: &str = "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:10\n#EXTINF:9.98,\nhttps://cdn.example/a/0.mp3\n#EXTINF:10.0,\n1.mp3?sig=1\n#EXTINF:4.5,\n2.mp3\n#EXT-X-ENDLIST\n";

#[test]
fn parses_segments_and_resolves_urls() {
    let base = Url::parse("https://cdn.example/a/index.m3u8?x=1").unwrap();
    let p = parse(PLAYLIST.as_bytes(), &base).unwrap();
    assert_eq!(p.segments.len(), 3);
    assert_eq!(p.segments[1].url, "https://cdn.example/a/1.mp3?sig=1");
    assert!((p.total - 24.48).abs() < 1e-3);
    assert!((p.segments[2].start - 19.98).abs() < 1e-3);
    assert!(p.init.is_none());
}

#[test]
fn finds_segment_for_time() {
    let base = Url::parse("https://cdn.example/a/index.m3u8").unwrap();
    let p = parse(PLAYLIST.as_bytes(), &base).unwrap();
    assert_eq!(segment_at(&p.segments, 0.0), 0);
    assert_eq!(segment_at(&p.segments, 9.99), 1);
    assert_eq!(segment_at(&p.segments, 20.0), 2);
    assert_eq!(segment_at(&p.segments, 100.0), 2);
}

#[test]
fn init_segment_and_extension() {
    let text = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:5,\nseg0.m4s\n#EXT-X-ENDLIST\n";
    let base = Url::parse("https://x.test/p/list.m3u8").unwrap();
    let p = parse(text.as_bytes(), &base).unwrap();
    assert_eq!(p.init.as_deref(), Some("https://x.test/p/init.mp4"));
    assert_eq!(guess_extension(&p.segments[0].url, true), Some("mp4"));
    assert_eq!(guess_extension("https://x/a.mp3?x=1", false), None);
}

#[test]
fn rejects_garbage() {
    let base = Url::parse("https://x.test/").unwrap();
    assert!(parse(b"nope", &base).is_err());
}
