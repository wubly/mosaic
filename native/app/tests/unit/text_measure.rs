use super::*;

#[test]
fn wraps_greedily() {
    assert_eq!(wrapped_lines(&[], 4.0, 100.0), 1);
    assert_eq!(wrapped_lines(&[40.0, 40.0], 4.0, 100.0), 1);
    assert_eq!(wrapped_lines(&[40.0, 40.0, 40.0], 4.0, 100.0), 2);
    assert_eq!(wrapped_lines(&[150.0, 10.0], 4.0, 100.0), 2);
    assert_eq!(wrapped_lines(&[50.0; 6], 0.0, 100.0), 3);
}

#[test]
fn wider_text_measures_wider() {
    let font = Font::DEFAULT;
    assert!(width("wide text here", 22.0, font) > width("a", 22.0, font));
}
