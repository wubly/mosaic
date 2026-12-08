use super::*;

#[test]
fn window_follows_the_current_track() {
    assert_eq!(window_start(0, 10), 0);
    assert_eq!(window_start(5, 400), 0);
    assert_eq!(window_start(100, 400), 92);
    assert_eq!(window_start(399, 400), 250);
    assert_eq!(window_start(-1, 0), 0);
}
