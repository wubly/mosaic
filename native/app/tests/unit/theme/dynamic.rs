use super::*;

#[test]
fn default_seed_generates_a_dark_scheme() {
    let p = palette_from_seed(DEFAULT_SEED);
    assert!(p.surface.r < 0.1 && p.surface.g < 0.1 && p.surface.b < 0.1);
    assert!(p.on_surface.r > 0.8);
    assert!(p.primary.r + p.primary.g + p.primary.b > 1.5);
    assert_eq!(p.error, Palette::default().error);
}

#[test]
fn seed_picks_the_dominant_colour() {
    let mut rgba = Vec::new();
    for _ in 0..400 {
        rgba.extend_from_slice(&[220, 30, 40, 255]);
    }
    let seed = seed_from_rgba(&rgba).expect("seed");
    assert!(seed.red > 150 && seed.green < 100, "got {seed:?}");
    assert!(seed_from_rgba(&[]).is_none());
}

#[test]
fn transition_runs_for_900ms_then_settles() {
    let mut t = DynamicTheme::default();
    let start = Instant::now();
    let target = palette_from_seed(Rgb {
        red: 200,
        green: 30,
        blue: 40,
    });
    t.transition_to(target, start);
    assert!(t.is_animating());
    t.tick(start + Duration::from_millis(450));
    assert!(t.is_animating());
    assert_ne!(t.current, target);
    t.tick(start + Duration::from_millis(950));
    assert!(!t.is_animating());
    assert_eq!(t.current, target);
}
