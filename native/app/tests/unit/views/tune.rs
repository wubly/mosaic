use super::*;

#[test]
fn labels_match_the_js() {
    assert_eq!(gain_label(3.0), "+3");
    assert_eq!(gain_label(-2.5), "-2.5");
    assert_eq!(gain_label(0.0), "0");
    assert_eq!(speed_label(1.0), "1.0×");
    assert_eq!(speed_label(1.5), "1.5×");
    assert_eq!(speed_label(1.25), "1.25×");
    assert_eq!(countdown(75), "1:15");
}

#[test]
fn eq_edits_follow_the_pane() {
    let mut s = Settings::default();
    apply_eq(&mut s, &Msg::EqGain(2, 4.5));
    assert!(s.eq_on);
    assert_eq!(s.eq_preset, "Custom");
    assert_eq!(s.eq_gains[2], 4.5);
    apply_eq(&mut s, &Msg::EqPreset(1));
    assert_eq!(s.eq_gains, [7.0, 4.0, 0.0, 0.0, 0.0]);
    assert!(s.eq_on);
    apply_eq(&mut s, &Msg::EqPreset(0));
    assert!(!s.eq_on);
    assert_eq!(s.eq_preset, "Flat");
}
