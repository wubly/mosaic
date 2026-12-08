use super::*;

fn sine(amp: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .flat_map(|i| {
            let v = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48000.0).sin() * amp;
            [v, v]
        })
        .collect()
}

fn tail_peak(buf: &[f32]) -> f32 {
    buf[buf.len() - 9600..]
        .iter()
        .fold(0.0f32, |m, s| m.max(s.abs()))
}

#[test]
fn loud_signal_is_reduced_toward_ratio() {
    let mut c = Compressor::new(48000);
    let mut buf = sine(0.5, 48000 * 3);
    for block in buf.chunks_mut(960) {
        c.process(block, true);
    }
    let reduction = 20.0 * (tail_peak(&buf) / 0.5).log10();
    assert!(reduction < -9.0 && reduction > -15.0, "{reduction}");
}

#[test]
fn quiet_signal_passes_and_disabled_bypasses() {
    let mut c = Compressor::new(48000);
    let mut quiet = sine(0.02, 48000);
    c.process(&mut quiet, true);
    assert!((tail_peak(&quiet) - 0.02).abs() < 0.001);
    let mut loud = sine(0.5, 4800);
    let copy = loud.clone();
    let mut off = Compressor::new(48000);
    off.process(&mut loud, false);
    assert_eq!(loud, copy);
}
