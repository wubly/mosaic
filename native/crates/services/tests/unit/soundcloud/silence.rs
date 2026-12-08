use super::*;

fn wave(lead: usize, body: usize, tail: usize) -> Vec<f64> {
    [vec![0.0; lead], vec![50.0; body], vec![0.0; tail]].concat()
}

#[test]
fn detects_long_lead_and_tail() {
    let samples = wave(40, 120, 40);
    let s = silence_from_samples(&samples, 200.0).unwrap();
    assert!((s.start - 39.7).abs() < 1e-9);
    assert!((s.end.unwrap() - 160.3).abs() < 1e-9);
}

#[test]
fn ignores_short_silence() {
    let samples = wave(2, 190, 2);
    let s = silence_from_samples(&samples, 200.0).unwrap();
    assert_eq!(
        s,
        Silence {
            start: 0.0,
            end: None
        }
    );
}

#[test]
fn needs_a_solid_run_and_enough_samples() {
    assert_eq!(silence_from_samples(&[0.0; 50], 100.0), None);
    assert_eq!(silence_from_samples(&[50.0; 5], 100.0), None);
    let spiky: Vec<f64> = (0..50)
        .map(|i| if i % 2 == 0 { 50.0 } else { 0.0 })
        .collect();
    assert_eq!(silence_from_samples(&spiky, 100.0), None);
}
