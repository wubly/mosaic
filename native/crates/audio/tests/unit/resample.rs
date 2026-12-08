use super::*;

fn sine(freq: f32, rate: u32, frames: usize) -> Vec<f32> {
    (0..frames)
        .flat_map(|n| {
            let v = (2.0 * std::f32::consts::PI * freq * n as f32 / rate as f32).sin() * 0.5;
            [v, v]
        })
        .collect()
}

fn run(in_rate: u32, out_rate: u32, frames: usize) -> Vec<f32> {
    let mut r = StereoResampler::new(in_rate, out_rate).unwrap();
    let mut out = Vec::new();
    let input = sine(1000.0, in_rate, frames);
    for (k, chunk) in input.chunks(1152 * 2).enumerate() {
        r.process::<()>(
            chunk,
            (k * 1152) as f64 / f64::from(in_rate),
            &mut |b, _| {
                out.extend_from_slice(b);
                Ok(())
            },
        )
        .unwrap();
    }
    r.finish::<()>(&mut |b, _| {
        out.extend_from_slice(b);
        Ok(())
    })
    .unwrap();
    out
}

#[test]
fn output_length_matches_ratio() {
    let out = run(44100, 48000, 44100);
    let frames = out.len() / 2;
    assert!((frames as i64 - 48000).abs() <= 1, "got {frames}");
}

#[test]
fn passthrough_when_rates_match() {
    let out = run(48000, 48000, 1000);
    assert_eq!(out.len(), 2000);
}

#[test]
fn preserves_pitch_and_level() {
    let out = run(44100, 48000, 44100);
    let mid = &out[2 * 20000..2 * 28000];
    let rms = (mid.iter().map(|s| s * s).sum::<f32>() / mid.len() as f32).sqrt();
    assert!((rms - 0.5 / 2f32.sqrt()).abs() < 0.01, "rms {rms}");
    let crossings = mid
        .as_chunks::<2>()
        .0
        .iter()
        .map(|f| f[0])
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .count();
    let hz = crossings as f32 / (8000.0 / 48000.0);
    assert!((hz - 1000.0).abs() < 20.0, "hz {hz}");
}
