use super::*;

#[test]
fn crossfade_slider_snaps_to_whole_seconds() {
    assert_eq!(crossfade_from_fraction(0.0), 0.0);
    assert_eq!(crossfade_from_fraction(0.5), 6.0);
    assert_eq!(crossfade_from_fraction(0.51), 6.0);
    assert_eq!(crossfade_from_fraction(1.4), 12.0);
    assert_eq!(crossfade_from_fraction(-1.0), 0.0);
}

#[test]
fn shortcut_table_matches_the_keyboard_handler() {
    let keys: Vec<_> = SHORTCUTS.iter().map(|(k, _)| *k).collect();
    for expected in ["Space", "M", "L", "Y", "F", "I", "/", "Ctrl + K"] {
        assert!(keys.contains(&expected), "{expected}");
    }
}
