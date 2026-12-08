use super::*;

#[test]
fn idle_handles_expire_and_can_load_again() {
    let mut cache = ImageCache::default();
    let now = Instant::now();
    let handle = Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
    cache.insert(("a".into(), 64), handle.clone(), now);
    cache.insert(("b".into(), 64), handle, now);
    let later = now + IDLE_EXPIRY / 2;
    assert!(cache.art("a", 64, later).is_some());
    // Long after, with nothing redrawn since: "a" is still on screen, "b" isn't.
    assert_eq!(cache.expire(now + IDLE_EXPIRY * 3), 1, "b went");
    assert!(cache.art("a", 64, later).is_some(), "a stayed");
    assert!(cache.art("b", 64, now).is_none(), "b loads again");
    assert_eq!(cache.take_wanted(), [("b".to_string(), 64)]);
}

#[test]
fn art_requests_once_and_fades_in_when_ready() {
    let mut cache = ImageCache::default();
    let now = Instant::now();
    assert!(cache.art("http://x/a.jpg", 64, now).is_none());
    assert!(cache.art("http://x/a.jpg", 64, now).is_none());
    assert_eq!(cache.take_wanted().len(), 1);
    assert!(!cache.has_wanted());

    let handle = Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
    cache.insert(("http://x/a.jpg".into(), 64), handle, now);
    let (_, opacity) = cache.art("http://x/a.jpg", 64, now).expect("ready");
    assert_eq!(opacity, 0.0);
    assert!(cache.is_fading(now));
    let (_, later) = cache
        .art("http://x/a.jpg", 64, now + Duration::from_millis(400))
        .expect("ready");
    assert_eq!(later, 1.0);
    assert!(cache.art("", 64, now).is_none());
}

#[test]
fn old_handles_are_dropped_over_capacity_and_can_reload() {
    let mut cache = ImageCache::default();
    let start = Instant::now();
    for i in 0..CAPACITY + 1 {
        let h = Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
        cache.insert(
            (format!("old{i}"), 64),
            h,
            start + Duration::from_millis(i as u64),
        );
    }
    assert_eq!(
        cache.ready.len(),
        CAPACITY + 1,
        "just-drawn images are kept"
    );
    let later = start + Duration::from_secs(10);
    let h = Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
    cache.insert(("new".into(), 64), h, later);
    assert!(cache.ready.len() <= CAPACITY * 3 / 4 + 1);
    assert!(cache.ready.contains_key(&("new".to_string(), 64)));
    assert!(
        cache.art("old0", 64, later).is_none(),
        "an evicted image asks again"
    );
    assert_eq!(cache.take_wanted().len(), 1);
}
