use super::*;

#[test]
fn frames_are_even_and_capped() {
    assert_eq!(output_size(1280, 720), (960, 540));
    assert_eq!(output_size(854, 480), (854, 480));
    assert_eq!(output_size(640, 360), (640, 360));
    // A portrait video keeps its shape.
    assert_eq!(output_size(405, 720), (404, 718));
    assert_eq!(output_size(1, 1), (2, 2));
}

/// Live check: `MOSAIC_TEST_VIDEO_URL=<url> cargo test -p mosaic video -- --ignored`.
#[test]
#[ignore]
fn decodes_a_live_stream_and_follows_the_clock() {
    let url = std::env::var("MOSAIC_TEST_VIDEO_URL").expect("MOSAIC_TEST_VIDEO_URL");
    let mut d = Decoder::start(&url, 1280, 720, 25, 30.0).expect("ffmpeg starts");
    let wait = |d: &mut Decoder, clock: f64| {
        let t = Instant::now();
        loop {
            let p = d.poll(clock);
            if p.frame.is_some() || p.restart || p.failed.is_some() {
                return p;
            }
            assert!(t.elapsed() < Duration::from_secs(20), "no frame");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    // The first frame is at 30.0 s and is due as soon as the clock reaches it.
    let p = wait(&mut d, 30.0);
    assert!(p.frame.is_some() && !p.restart && p.failed.is_none());
    // Half a second on, a frame for that moment is there.
    assert!(wait(&mut d, 30.5).frame.is_some());
    // A seek back leaves the decoded part, and so does one far forward.
    let t = Instant::now();
    while !d.poll(10.0).restart {
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut d = Decoder::start(&url, 1280, 720, 25, 30.0).unwrap();
    wait(&mut d, 30.0);
    let t = Instant::now();
    while !d.poll(90.0).restart {
        assert!(t.elapsed() < Duration::from_secs(8));
        std::thread::sleep(Duration::from_millis(10));
    }
}
