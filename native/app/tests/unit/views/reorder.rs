use super::*;
use crate::theme::sizes::row_h;

#[test]
fn move_item_shifts_neighbours() {
    let mut v = vec![0, 1, 2, 3, 4];
    move_item(&mut v, 1, 3);
    assert_eq!(v, [0, 2, 3, 1, 4]);
    move_item(&mut v, 4, 0);
    assert_eq!(v, [4, 0, 2, 3, 1]);
    move_item(&mut v, 9, 0);
    assert_eq!(v, [4, 0, 2, 3, 1]);
}

#[test]
fn preview_matches_the_final_order() {
    assert_eq!(preview_order(4, 0, 2), [1, 2, 0, 3]);
    assert_eq!(preview_order(4, 3, 3), [0, 1, 2, 3]);
}

#[test]
fn target_moves_in_whole_rows_and_clamps() {
    assert_eq!(target_for(2, 6, 100.0, 100.0 + row_h() * 1.4), 3);
    assert_eq!(target_for(2, 6, 100.0, 100.0 - row_h() * 5.0), 0);
    assert_eq!(target_for(2, 6, 100.0, 9999.0), 5);
    assert_eq!(target_for(0, 1, 0.0, 500.0), 0);
}
