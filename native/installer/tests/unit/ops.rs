use super::*;
use std::cmp::Ordering::*;

#[test]
fn versions() {
    assert_eq!(compare_versions("0.7.1", "0.7.0"), Greater);
    assert_eq!(compare_versions("0.10.0", "0.9.9"), Greater);
    assert_eq!(compare_versions("0.7", "0.7.0"), Equal);
    assert_eq!(compare_versions("0.7.0-beta", "0.7.1"), Less);
}

#[test]
fn paths() {
    assert!(same_path(
        Path::new(r"C:\A\Mosaic\"),
        Path::new(r"c:\a\mosaic")
    ));
    assert!(!same_path(Path::new(r"C:\A"), Path::new(r"C:\B")));
}
