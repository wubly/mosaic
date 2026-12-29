use super::*;
use crate::theme::sizes::row_h;

#[test]
fn visible_range_covers_the_viewport_plus_overscan() {
    assert_eq!(visible_range(1000, 0.0, 540.0, 200.0), (0, 18));
    let (s, e) = visible_range(1000, 5000.0, 540.0, 200.0);
    assert!(s <= (4800.0 / row_h()) as usize - 8 + 1 && e >= ((4800.0 + 540.0) / row_h()) as usize);
    assert!(e - s < 40);
    assert_eq!(visible_range(5, 99999.0, 500.0, 0.0), (5, 5));
    assert_eq!(visible_range(0, 0.0, 500.0, 0.0), (0, 0));
}
