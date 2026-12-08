use super::*;

#[test]
fn mix_matches_css_color_mix() {
    let a = hex(0xd0bcff);
    let b = hex(0x2b2930);
    let m = mix(a, b, 0.18);
    let near = |x: f32, y: f32| (x - y).abs() < 0.002;
    assert!(near(m.r, 0.18 * a.r + 0.82 * b.r));
    assert!(near(m.b, 0.18 * a.b + 0.82 * b.b));
    assert_eq!(m.a, 1.0);
}

#[test]
fn mix_with_transparent_keeps_hue_and_scales_alpha() {
    let a = hex(0xe6e0e9);
    let m = mix(a, Color::TRANSPARENT, 0.1);
    assert!((m.a - 0.1).abs() < 1e-6);
    assert!((m.r - a.r).abs() < 1e-6);
    assert_eq!(
        mix(Color::TRANSPARENT, Color::TRANSPARENT, 0.5),
        Color::TRANSPARENT
    );
}

#[test]
fn lerp_endpoints_and_midpoint_in_linear_space() {
    let (a, b) = (Color::BLACK, Color::WHITE);
    assert_eq!(lerp(a, b, 0.0), a);
    assert!((lerp(a, b, 1.0).r - 1.0).abs() < 1e-6);
    let mid = lerp(a, b, 0.5).r;
    assert!(
        (mid - 0.735).abs() < 0.01,
        "linear midpoint is ~0.735 in sRGB, got {mid}"
    );
}
