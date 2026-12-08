use super::*;

fn run(speed: f32, secs: usize) -> Vec<f32> {
    let rate = 48_000;
    let mut s = Stretcher::new(rate);
    let mut out = Vec::new();
    let total = rate as usize * secs;
    for start in (0..total).step_by(1024) {
        let block: Vec<f32> = (start..(start + 1024).min(total))
            .flat_map(|i| {
                let v = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin() * 0.5;
                [v, v]
            })
            .collect();
        s.process(&block, speed, &mut out);
    }
    s.flush(&mut out);
    out
}

#[test]
fn output_length_follows_speed() {
    let out = run(1.5, 6);
    let secs = out.len() as f32 / 2.0 / 48_000.0;
    assert!((secs - 4.0).abs() < 0.2, "{secs}");
    let slow = run(0.5, 2);
    let secs = slow.len() as f32 / 2.0 / 48_000.0;
    assert!((secs - 4.0).abs() < 0.2, "{secs}");
}

#[test]
fn pitch_is_preserved() {
    let out = run(1.5, 4);
    let mid: Vec<f32> = out
        .as_chunks::<2>()
        .0
        .iter()
        .map(|f| f[0])
        .skip(48_000)
        .take(48_000)
        .collect();
    let crossings = mid.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    assert!((crossings as f32 - 440.0).abs() < 8.0, "{crossings}");
    let lead = out
        .as_chunks::<2>()
        .0
        .iter()
        .take_while(|f| f[0].abs() < 0.01)
        .count();
    assert!(lead < 2400, "leading silence {lead}");
}
