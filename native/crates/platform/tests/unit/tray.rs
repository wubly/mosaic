use super::*;

#[test]
fn menu_matches_the_electron_tray() {
    let labels: Vec<_> = MENU.iter().map(|m| m.map(|(_, l)| l)).collect();
    assert_eq!(
        labels,
        [
            Some("Open Mosaic"),
            None,
            Some("Play / pause"),
            Some("Next"),
            Some("Previous"),
            None,
            Some("Quit")
        ]
    );
}
