use super::*;

fn line(t: f64, text: &str, words: Option<Vec<(f64, &str)>>) -> LyricLine {
    LyricLine {
        t,
        text: text.into(),
        words: words.map(|w| {
            w.into_iter()
                .map(|(t, w)| LyricWord {
                    t,
                    w: w.into(),
                    end: None,
                    gap: true,
                })
                .collect()
        }),
    }
}

#[test]
fn word_stamped_lines() {
    let lines = [
        line(1.0, "a b", Some(vec![(1.0, "a"), (1.5, "b")])),
        line(5.0, "c", None),
    ];
    let t = build_timings(&lines);
    assert_eq!(
        t[0][0],
        WordTiming {
            w: "a".into(),
            s: 1.0,
            e: 1.5,
            gap: true,
        }
    );
    assert!((t[0][1].e - 2.3).abs() < 1e-9);
    assert!(!t[0][1].gap, "nothing follows the last word");
    let lines = [line(1.0, "a", Some(vec![(1.0, "a")])), line(1.4, "b", None)];
    assert_eq!(build_timings(&lines)[0][0].e, 1.4);
}

#[test]
fn estimated_lines() {
    let lines = [line(10.0, "ab cde", None), line(12.0, "x", None)];
    let t = build_timings(&lines);
    let singing = (12.0f64 - 10.0 - 0.15)
        .max(0.4)
        .min((6.0f64 / 9.0).max(1.0));
    assert_eq!(singing, 1.0);
    assert!((t[0][0].e - t[0][0].s - 3.0 / 7.0).abs() < 1e-9);
    assert!((t[0][1].e - 11.0).abs() < 1e-9);
    assert_eq!(t[0][1].s, t[0][0].e);
    let last = build_timings(&[line(0.0, "solo", None)]);
    assert!((last[0][0].e - 1.0).abs() < 1e-9);
}

#[test]
fn a_known_end_beats_the_next_word() {
    let mut l = line(1.0, "a b", Some(vec![(1.0, "a"), (3.0, "b")]));
    l.words.as_mut().unwrap()[0].end = Some(1.5);
    let t = build_timings(&[l]);
    assert_eq!(t[0][0].e, 1.5);
    assert_eq!(t[0][0].progress(0.5), 0.0);
    assert_eq!(t[0][0].progress(1.25), 0.5);
    assert_eq!(t[0][0].progress(2.0), 1.0);
}

#[test]
fn clamps() {
    assert_eq!(clamp01(-1.0), 0.0);
    assert_eq!(clamp01(2.0), 1.0);
}
