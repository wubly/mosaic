use super::*;

#[test]
fn sine_peaks_in_the_right_bin() {
    let (tap, mut analyser) = analyser_pair();
    let mut out = [0u8; BINS];
    let mut n = 0usize;
    for _ in 0..40 {
        let block: Vec<f32> = (0..FFT_SIZE)
            .flat_map(|_| {
                let v = (2.0 * std::f32::consts::PI * 1000.0 * n as f32 / 48000.0).sin() * 0.02;
                n += 1;
                [v, v]
            })
            .collect();
        tap.push(&block);
        analyser.byte_frequency_data(&mut out);
    }
    let peak = out.iter().enumerate().max_by_key(|(_, v)| **v).unwrap().0;
    assert_eq!(peak, 11);
    assert!(out[11] > 100);
    assert!(out[100] < 20);
}

#[test]
fn silence_is_zero() {
    let (_tap, mut analyser) = analyser_pair();
    let mut out = [1u8; BINS];
    analyser.byte_frequency_data(&mut out);
    assert!(out.iter().all(|b| *b == 0));
}
