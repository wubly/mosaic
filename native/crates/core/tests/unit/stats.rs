use super::*;

fn stat(id: u64, artist: &str, count: u64, seconds: f64) -> (String, PlayStat) {
    let track = serde_json::from_value(serde_json::json!({
        "id": id, "source": "soundcloud", "title": format!("t{id}"), "artist": artist
    }))
    .unwrap();
    (
        id.to_string(),
        PlayStat {
            track,
            count,
            seconds,
        },
    )
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 22).unwrap()
}

fn days(keys: &[(&str, f64)]) -> HashMap<String, f64> {
    keys.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

#[test]
fn aggregates_and_sorts() {
    let plays: IndexMap<_, _> = [
        stat(1, "A", 2, 100.0),
        stat(2, "B", 5, 50.0),
        stat(3, "A", 4, 10.0),
    ]
    .into_iter()
    .collect();
    let s = summarize(&plays, &HashMap::new(), today());
    assert_eq!(s.plays, 11);
    assert_eq!(s.seconds, 160.0);
    assert_eq!(s.artist_count, 2);
    assert_eq!(s.tracks[0].count, 5);
    assert_eq!(s.artists[0].name, "A");
    assert_eq!(s.artists[0].count, 6);
    assert_eq!(s.artists[0].top.count, 4);
}

#[test]
fn streak_counts_back_from_today() {
    let d = days(&[
        ("2026-11-22", 10.0),
        ("2026-11-21", 10.0),
        ("2026-11-20", 10.0),
        ("2026-11-18", 10.0),
    ]);
    assert_eq!(summarize(&IndexMap::new(), &d, today()).streak, 3);
}

#[test]
fn empty_today_does_not_break_streak() {
    let d = days(&[("2026-11-21", 10.0), ("2026-11-20", 10.0)]);
    let s = summarize(&IndexMap::new(), &d, today());
    assert_eq!(s.streak, 2);
    assert_eq!(
        summarize(&IndexMap::new(), &days(&[("2026-11-19", 5.0)]), today()).streak,
        0
    );
}

#[test]
fn week_and_window() {
    let d = days(&[
        ("2026-11-22", 10.0),
        ("2026-11-16", 5.0),
        ("2026-11-15", 99.0),
    ]);
    let s = summarize(&IndexMap::new(), &d, today());
    assert_eq!(s.recent.len(), 14);
    assert_eq!(s.recent[13].date, today());
    assert_eq!(s.week, 15.0);
}
