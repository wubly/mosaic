use super::*;

#[test]
fn curves_are_equal_power_pair() {
    for i in 0..=10 {
        let t = i as f32 / 10.0;
        let fade_in = ease(Curve::In, t);
        let fade_out = 1.0 - ease(Curve::Out, t);
        assert!((fade_in * fade_in + fade_out * fade_out - 1.0).abs() < 1e-5);
    }
}

#[test]
fn ramp_reaches_target() {
    let mut f = FadeRun::new(0.0, 1.0, 4, Curve::Linear, AfterFade::Nothing);
    let steps: Vec<_> = (0..4).map(|_| f.step()).collect();
    assert_eq!(steps[3], (1.0, true));
    assert!((steps[0].0 - 0.25).abs() < 1e-6);
    assert!(!steps[2].1);
}
