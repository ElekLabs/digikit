use super::*;

#[test]
fn pieces_join_and_are_cut_before_the_nul() {
    let mut t = RowText::<8>::EMPTY;
    t.out().put("AB").number(0).tenths(123);
    assert_eq!(t.as_str(), "AB012.3");
    t.out().put("X");
    assert_eq!(t.as_str(), "AB012.3");
}

#[test]
fn a_piece_ends_at_its_nul() {
    let mut t = RowText::<8>::EMPTY;
    t.out().push(b"AB\0CD");
    assert_eq!(t.as_str(), "AB");
}
