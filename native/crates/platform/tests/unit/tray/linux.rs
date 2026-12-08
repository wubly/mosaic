use super::*;

#[test]
fn pixels_become_argb() {
    let icon = TrayIcon {
        width: 1,
        height: 1,
        rgba: vec![10, 20, 30, 255],
    };
    let a = argb(&icon);
    assert_eq!(a.data, [255, 10, 20, 30]);
    assert_eq!((a.width, a.height), (1, 1));
}
