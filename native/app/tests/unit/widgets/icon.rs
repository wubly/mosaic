use super::*;

#[test]
fn every_icon_has_a_codepoint() {
    for icon in Icon::ALL {
        assert_ne!(
            icon.glyph(),
            '\u{fffd}',
            "{icon:?} ({}) is not in the font table",
            icon.name()
        );
    }
}
