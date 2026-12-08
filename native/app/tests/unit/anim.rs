use super::*;

#[test]
fn spring_converges_without_overshooting_a_critically_damped_target() {
    let mut s = Spring::new(0.0, 260.0, 30.0);
    s.set_target(1.0);
    let mut peak = 0.0f32;
    for _ in 0..600 {
        s.step(Duration::from_millis(16));
        peak = peak.max(s.value);
    }
    assert!(s.is_settled());
    assert_eq!(s.value, 1.0);
    assert!(peak < 1.05, "260/30 is close to critical: peak {peak}");
}

#[test]
fn underdamped_spring_overshoots() {
    let mut s = Spring::new(0.0, 140.0, 20.0);
    s.set_target(1.0);
    let mut peak = 0.0f32;
    for _ in 0..300 {
        s.step(Duration::from_millis(16));
        peak = peak.max(s.value);
    }
    assert!(peak > 1.0);
}

#[test]
fn settled_spring_does_not_move() {
    let mut s = Spring::new(5.0, 100.0, 10.0);
    s.step(Duration::from_secs(1));
    assert_eq!(s.value, 5.0);
    assert!(s.is_settled());
}

#[test]
fn spring_far_from_zero_settles_despite_float_precision() {
    // The stuck state seen on the lyrics scroll spring: each substep moves the value by less
    // than f32 can represent at 1650, so it never reached the target or slowed further.
    let mut s = Spring {
        value: 1650.106,
        velocity: 0.010_375_979,
        target: 1650.1077,
        stiffness: 170.0,
        damping: 28.0,
    };
    s.step(Duration::from_millis(3));
    assert!(s.is_settled(), "{s:?}");
    assert_eq!(s.value, 1650.1077);

    let mut s = Spring::new(0.0, 170.0, 28.0);
    s.set_target(1650.1077);
    for _ in 0..2000 {
        s.step(Duration::from_micros(2_778));
    }
    assert!(s.is_settled(), "{s:?}");
}

#[test]
fn tween_follows_its_ease() {
    let now = Instant::now();
    let t = Tween::new(0.0, 10.0, now, Duration::from_millis(100), Ease::Linear);
    assert_eq!(t.at(now), 0.0);
    assert!((t.at(now + Duration::from_millis(50)) - 5.0).abs() < 1e-4);
    assert_eq!(t.at(now + Duration::from_millis(200)), 10.0);
    assert!(t.is_done(now + Duration::from_millis(100)));
}

#[test]
fn bezier_hits_endpoints_and_is_monotonic() {
    assert!(cubic_bezier(0.25, 0.1, 0.25, 1.0, 0.0).abs() < 1e-3);
    assert!((cubic_bezier(0.25, 0.1, 0.25, 1.0, 1.0) - 1.0).abs() < 1e-3);
    let mut last = 0.0;
    for i in 0..=20 {
        let v = cubic_bezier(0.3, 0.0, 0.0, 1.0, i as f32 / 20.0);
        assert!(v >= last - 1e-4);
        last = v;
    }
}

#[test]
fn clock_reports_activity_until_everything_settles() {
    let mut clock = AnimationClock::default();
    let now = Instant::now();
    clock.spring("pill", 0.0, 500.0, 36.0);
    assert!(!clock.is_active(now));
    clock.spring("pill", 1.0, 500.0, 36.0);
    assert!(clock.is_active(now));
    let mut t = now;
    for _ in 0..200 {
        t += Duration::from_millis(16);
        clock.tick(t);
    }
    assert!(!clock.is_active(t));
    assert_eq!(clock.value("pill", 0.0), 1.0);
}

#[test]
fn presence_fades_in_and_back_out() {
    let mut clock = AnimationClock::default();
    let start = Instant::now();
    clock.presence("panel", false, start);
    assert_eq!(clock.get("panel"), None, "closed keys are never created");
    clock.presence("panel", true, start);
    assert_eq!(clock.value("panel", 0.0), 0.0);
    assert!(clock.is_active(start));
    let mut t = start;
    for _ in 0..30 {
        t += Duration::from_millis(16);
        clock.tick(t);
    }
    assert_eq!(clock.value("panel", 0.0), 1.0);
    clock.presence("panel", false, t);
    assert!(clock.is_active(t));
    for _ in 0..30 {
        t += Duration::from_millis(16);
        clock.tick(t);
    }
    assert_eq!(clock.value("panel", 1.0), 0.0);
    assert!(!clock.is_active(t));
}
