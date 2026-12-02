use super::*;

#[test]
fn a_table_has_the_columns_it_was_given_in_order_and_the_bytes_of_them_together() {
    let t = TablePlace::new("t", 10, 4)
        .column(ColumnPlace::with_vacant_row(0x1000, 60, -1))
        .column(ColumnPlace::with_vacant_words(0x2000, 28, &[1, 2]));
    let mut c = t.columns().map(|c| c.base);
    assert_eq!(
        (c.next(), c.next(), c.next()),
        (Some(0x1000), Some(0x2000), None)
    );
    assert_eq!(t.row_bytes(), 88);
    assert_eq!(TablePlace::none("n").row_bytes(), 0);
}

#[test]
fn a_ninth_column_is_dropped() {
    let mut t = TablePlace::new("t", 0, 1);
    for i in 0..COLUMNS + 1 {
        t = t.column(ColumnPlace::with_vacant_row(i as u32, 4, 0));
    }
    assert_eq!(t.columns().count(), COLUMNS);
}
