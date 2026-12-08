use super::*;

#[test]
fn shown_times_exclude_the_trimmed_silence() {
    assert_eq!(shown_times(12.0, 200.0, 2.0, 10.0), (10.0, 188.0));
    assert_eq!(shown_times(1.0, 200.0, 2.0, 0.0), (0.0, 198.0));
    assert_eq!(shown_times(199.0, 200.0, 2.0, 10.0), (188.0, 188.0));
    assert_eq!(shown_times(5.0, 0.0, 0.0, 0.0), (5.0, 0.0));
}
