use super::*;

#[test]
fn the_wave_stays_in_range_and_cycles() {
    let start = epoch();
    for ms in (0..3000).step_by(70) {
        let w = wave(start + Duration::from_millis(ms));
        assert!((0.0..=1.0).contains(&w), "{w}");
    }
    assert!(wave(start) < 0.01);
    assert!(wave(start + Duration::from_secs_f32(PERIOD / 2.0)) > 0.99);
}
