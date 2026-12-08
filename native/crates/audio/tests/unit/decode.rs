use super::*;

#[test]
fn stereo_conversion() {
    let mut out = Vec::new();
    to_stereo(&[0.1, 0.2], 1, &mut out);
    assert_eq!(out, [0.1, 0.1, 0.2, 0.2]);
    out.clear();
    to_stereo(&[0.1, 0.2], 2, &mut out);
    assert_eq!(out, [0.1, 0.2]);
    out.clear();
    to_stereo(&[1.0, 1.0, 0.0, 0.0, 0.0, 0.0], 6, &mut out);
    assert_eq!(out.len(), 2);
    assert!((out[0] - 0.7).abs() < 1e-6);
}
