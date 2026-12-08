use super::*;

fn gain_db(eq_gains: [f32; 5], freq: f32) -> f32 {
    let rate = 48_000;
    let mut eq = Eq::new(rate);
    eq.set_target(eq_gains);
    let n = rate as usize;
    let mut buf: Vec<f32> = (0..n)
        .flat_map(|i| {
            let v = (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin() * 0.1;
            [v, v]
        })
        .collect();
    for block in buf.chunks_mut(960) {
        eq.process(block);
    }
    let tail = &buf[n..];
    let rms = (tail.iter().map(|s| s * s).sum::<f32>() / tail.len() as f32).sqrt();
    20.0 * (rms / (0.1 / 2f32.sqrt())).log10()
}

#[test]
fn peaking_band_boosts_its_centre() {
    let g = gain_db([0.0, 0.0, 6.0, 0.0, 0.0], 910.0);
    assert!((g - 6.0).abs() < 0.3, "{g}");
    assert!(gain_db([0.0, 0.0, 6.0, 0.0, 0.0], 60.0).abs() < 0.3);
}

#[test]
fn shelves_reach_full_gain_far_from_corner() {
    assert!((gain_db([6.0, 0.0, 0.0, 0.0, 0.0], 20.0) - 6.0).abs() < 0.5);
    assert!((gain_db([0.0, 0.0, 0.0, 0.0, -6.0], 20000.0) + 6.0).abs() < 0.8);
}

#[test]
fn flat_is_bypassed() {
    let mut eq = Eq::new(48000);
    let mut buf = vec![0.5; 200];
    eq.process(&mut buf);
    assert!(buf.iter().all(|s| *s == 0.5));
}
