use super::*;

#[test]
fn formats_time() {
    assert_eq!(fmt_secs(0.0), "0:00");
    assert_eq!(fmt_secs(65.9), "1:05");
    assert_eq!(fmt_secs(-3.0), "0:00");
    assert_eq!(fmt_secs(f64::NAN), "0:00");
    assert_eq!(fmt_ms(215_000), "3:35");
    assert_eq!(hm(59.0), "0m");
    assert_eq!(hm(3720.0), "1h 2m");
    assert_eq!(ago(0, 30_000), "just now");
    assert_eq!(ago(0, 5 * 60_000), "5 min ago");
    assert_eq!(ago(0, 3 * 3_600_000), "3 h ago");
    assert_eq!(ago(0, 2 * 86_400_000), "2 d ago");
}
