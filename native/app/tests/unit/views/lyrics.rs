use super::*;

fn line(t: f64) -> LyricLine {
    LyricLine {
        t,
        text: "x".into(),
        words: None,
    }
}

#[test]
fn active_line_follows_the_playhead() {
    let lines = [line(1.0), line(5.0), line(9.0)];
    assert_eq!(active_line(&lines, 0.5), -1);
    assert_eq!(active_line(&lines, 1.0), 0);
    assert_eq!(active_line(&lines, 6.0), 1);
    assert_eq!(active_line(&lines, 99.0), 2);
    assert_eq!(active_line(&[], 3.0), -1);
}

#[test]
fn lines_fade_out_at_the_viewport_edges() {
    assert_eq!(edge_fade(300.0, 600.0, 96.0), 1.0);
    assert_eq!(edge_fade(0.0, 600.0, 96.0), 0.0);
    assert_eq!(edge_fade(600.0, 600.0, 96.0), 0.0);
    let near = edge_fade(30.0, 600.0, 96.0);
    assert!(near > 0.0 && near < 0.5, "{near}");
}

#[test]
fn scrolling_pauses_following_for_a_moment() {
    let at = Instant::now();
    assert!(!holds(None, at));
    assert!(holds(Some(at), at));
    // The frame clock may be behind while nothing plays.
    assert!(holds(Some(at + Duration::from_secs(9)), at));
    assert!(!holds(Some(at), at + BROWSE_HOLD));
}

#[test]
fn opacity_steps_with_distance() {
    assert_eq!(line_opacity(0.0), 1.0);
    assert!((line_opacity(1.0) - 0.55).abs() < 1e-6);
    assert!((line_opacity(2.0) - 0.55).abs() < 1e-6);
    assert!((line_opacity(3.0) - 0.28).abs() < 1e-6);
    assert!((line_opacity(6.0) - 0.22).abs() < 1e-6);
    assert!(line_opacity(0.5) < 1.0 && line_opacity(0.5) > 0.55);
}

#[test]
fn labels_match_the_js() {
    assert_eq!(kind_label(LyricsKind::Plain), "Unsynced");
    assert_eq!(kind_label(LyricsKind::Word), "Word synced");
    assert_eq!(kind_label(LyricsKind::None), "No lyrics");
}

#[test]
fn the_overlay_matches_a_finished_word() {
    for (want, under) in [(1.0, 0.42), (0.75, 0.4), (0.23, 0.23)] {
        let a = over(want, under);
        assert!((a + under * (1.0 - a) - want).abs() < 1e-6);
    }
}
