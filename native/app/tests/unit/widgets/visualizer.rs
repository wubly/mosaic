use super::*;

#[test]
fn bins_mirror_around_the_centre() {
    assert_eq!(bin_for(19), bin_for(20));
    assert_eq!(bin_for(0), bin_for(39));
    assert!(bin_for(0) > bin_for(19));
    assert_eq!(
        bin_for(19),
        1 + ((0.5f32 / 20.0).powf(1.4) * 110.0).floor() as usize
    );
}

#[test]
fn smoothing_attacks_fast_and_releases_slowly() {
    assert!((smooth(0.0, 1.0) - 0.5).abs() < 1e-6);
    assert!((smooth(1.0, 0.0) - 0.88).abs() < 1e-6);
    assert!(is_silent(&[0.0; BARS]));
}
