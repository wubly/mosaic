use super::*;

fn sine(rate: u32, hz: f32, amp: f32, secs: f32) -> Vec<f32> {
    (0..(rate as f32 * secs) as usize)
        .flat_map(|i| {
            let v = amp * (std::f32::consts::TAU * hz * i as f32 / rate as f32).sin();
            [v, v]
        })
        .collect()
}

#[test]
fn a_full_scale_sine_in_both_channels_reads_zero_lufs() {
    // BS.1770's reference: a 0 dBFS 997 Hz sine reads −3.01 LUFS in one channel, so 0.0
    // with the same signal in both.
    let mut m = LoudnessMeter::new(48_000);
    m.push(&sine(48_000, 997.0, 1.0, 3.0));
    let l = m.integrated().unwrap();
    assert!((l - 0.0).abs() < 0.3, "{l}");
}

#[test]
fn levels_follow_amplitude_and_gain_targets_minus_fourteen() {
    let mut loud = LoudnessMeter::new(44_100);
    loud.push(&sine(44_100, 1000.0, 0.5, 2.0));
    let mut quiet = LoudnessMeter::new(44_100);
    quiet.push(&sine(44_100, 1000.0, 0.05, 2.0));
    let (l, q) = (loud.integrated().unwrap(), quiet.integrated().unwrap());
    assert!((l - q - 20.0).abs() < 0.2, "{l} {q}");
    // −6 LUFS-ish is cut to −14.
    let g = 20.0 * loud.gain().unwrap().log10();
    assert!((l + g - TARGET_LUFS).abs() < 0.2, "{l} {g}");
    // The quiet one (−26 LUFS) would need +12 dB; lifts stop at +9.
    let g = 20.0 * quiet.gain().unwrap().log10();
    assert!((g - MAX_BOOST_DB).abs() < 0.01, "{q} {g}");
    // A slightly quiet one gets all of it.
    let mut soft = LoudnessMeter::new(44_100);
    soft.push(&sine(44_100, 1000.0, 0.1, 2.0));
    let s = soft.integrated().unwrap();
    let g = 20.0 * soft.gain().unwrap().log10();
    assert!((s + g - TARGET_LUFS).abs() < 0.2, "{s} {g}");
}

#[test]
fn a_lift_never_clips_and_silence_has_no_level() {
    // Quiet on average but with a full-scale click: no lift at all.
    let mut m = LoudnessMeter::new(48_000);
    let mut audio = sine(48_000, 1000.0, 0.02, 2.0);
    audio[1000] = 1.0;
    m.push(&audio);
    assert!(m.gain().unwrap() <= 1.0);
    let mut silent = LoudnessMeter::new(48_000);
    silent.push(&vec![0.0; 48_000 * 2]);
    assert!(silent.integrated().is_none());
    assert!(silent.measured_secs() > 0.9);
}

#[test]
fn quiet_passages_dont_drag_the_level_down() {
    // A loud song with a long near-silent intro: the relative gate leaves the intro out.
    let mut with_intro = LoudnessMeter::new(48_000);
    with_intro.push(&sine(48_000, 1000.0, 0.003, 5.0));
    with_intro.push(&sine(48_000, 1000.0, 0.5, 5.0));
    let mut plain = LoudnessMeter::new(48_000);
    plain.push(&sine(48_000, 1000.0, 0.5, 5.0));
    let (a, b) = (
        with_intro.integrated().unwrap(),
        plain.integrated().unwrap(),
    );
    assert!((a - b).abs() < 0.3, "{a} {b}");
}
