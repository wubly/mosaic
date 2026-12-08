use super::*;

#[test]
fn pointer_snaps_to_half_decibels() {
    let b = Rectangle::new(Point::ORIGIN, Size::new(40.0, 132.0));
    assert_eq!(value_at(b, 0.0), 12.0);
    assert_eq!(value_at(b, 132.0), -12.0);
    assert_eq!(value_at(b, 66.0), 0.0);
    assert_eq!(value_at(b, 33.0), 6.0);
    assert_eq!(value_at(b, 1000.0), -12.0);
}
