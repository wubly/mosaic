use super::*;

#[test]
fn tiles_light_up_in_the_js_order() {
    assert_eq!(lit_tiles(0).iter().filter(|b| **b).count(), 3);
    assert_eq!(lit_tiles(4), [true; 9]);
    let first = lit_tiles(0);
    assert!(first[0] && first[1] && first[2] && !first[3]);
    let second = lit_tiles(1);
    assert!(second[5] && second[8] && !second[7]);
}

#[test]
fn folder_names_come_from_the_last_component() {
    assert_eq!(base_name("/home/u/Music/"), "Music");
    assert_eq!(base_name("C:\\Music"), "Music");
}
