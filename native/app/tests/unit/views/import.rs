use super::*;

fn m(i: u64) -> Match {
    Match {
        track: serde_json::from_value(
            serde_json::json!({"id": i, "source": "soundcloud", "title": "t", "artist": "a"}),
        )
        .unwrap(),
        score: 0.9,
    }
}

#[test]
fn counts_follow_results_and_skips() {
    let mut s = State {
        results: vec![Some(Some(m(1))), Some(None), None, Some(Some(m(2)))],
        ..State::default()
    };
    assert_eq!((s.done(), s.missing(), s.matched().len()), (3, 1, 2));
    s.skip.insert(0);
    assert_eq!(s.matched().len(), 1);
}
