use super::*;

#[test]
fn pointer_maps_to_a_clamped_fraction() {
    let b = Rectangle::new(Point::new(100.0, 0.0), Size::new(200.0, 28.0));
    assert_eq!(fraction_at(b, 100.0), 0.0);
    assert_eq!(fraction_at(b, 200.0), 0.5);
    assert_eq!(fraction_at(b, 999.0), 1.0);
    assert_eq!(fraction_at(b, -5.0), 0.0);
}
