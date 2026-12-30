use super::*;

const ROW: StockRow = [2, 25, 0, 0, 0, 0, 0x0010_ffff, 0x80, 0, 0, 0, 0, 0];

#[test]
fn another_row_at_the_code_changes_the_check() {
    for word in [0, 1, 6, 7] {
        let mut other = ROW;
        other[word] += 1;
        assert_ne!(check(&other), check(&ROW), "word {word}");
    }
    let mut moved_range = ROW;
    moved_range[3] = 99;
    assert_eq!(check(&moved_range), check(&ROW));
}

#[test]
fn a_row_of_a_stock_machine_needs_that_machine() {
    assert_eq!(machine(&ROW, 7), 2);
    let mut filter = ROW;
    filter[0] = 7;
    assert_eq!(machine(&filter, 7), ANY_MACHINE);
    filter[0] = u32::MAX;
    assert!(!is_knob(&filter));
}

#[test]
fn the_names_are_the_texts_of_the_row() {
    let mut row = ROW;
    (row[NAME_WORD], row[OWNER_NAME_WORD], row[SHORT_NAME_WORD]) = (10, 11, 12);
    let names = names(&row);
    assert_eq!((names.name, names.owner, names.short_name), (10, 11, 12));
}
