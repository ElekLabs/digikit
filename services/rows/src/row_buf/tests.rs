use super::*;

#[test]
fn words_and_bytes_land_where_they_are_set_and_a_place_past_the_row_is_ignored() {
    let mut r = ParamRow::new(2);
    r.set(0, 0x0102_0304);
    r.set(1, 0xa0b0_c0d0);
    r.set(2, 0xffff_ffff);
    r.set_at(7, &[1, 2]);
    assert_eq!(r.bytes(), [1, 2, 3, 4, 0xa0, 0xb0, 0xc0, 1]);
    assert_eq!(
        (r.word(0), r.word(1), r.word(2)),
        (0x0102_0304, 0xa0b0_c001, 0)
    );
}

#[test]
fn a_row_grows_by_words_up_to_the_buffer() {
    let mut r = ParamRow::new(15);
    r.grow(7);
    assert_eq!(r.bytes().len(), 88);
    r.grow(100);
    assert_eq!(r.bytes().len(), ROW_MAX);
}

#[test]
fn a_type_row_has_the_bytes_of_its_columns_one_after_the_other() {
    let mut r = TypeRow::zeroed(81);
    r.set_at(80, &[5]);
    assert_eq!((r.bytes().len(), r.bytes()[80]), (81, 5));
}
