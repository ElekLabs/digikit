use super::*;

fn row() -> StockRow {
    let mut row = [0; 13];
    (row[0], row[1], row[6], row[7]) = (45, 39, 74, 3);
    row
}

#[test]
fn an_item_number_names_one_knob_and_back() {
    let (knob, row) = (Knob::new(45, 39), row());
    assert_eq!(Knob::of_item(knob.item(&row)), Some((knob, tag(&row))));
    assert_eq!(Knob::of_item(1 << 28), None);
}

#[test]
fn the_item_number_of_a_knob_changes_with_what_its_row_is() {
    let (knob, mut other) = (Knob::new(45, 39), row());
    other[6] = 75;
    assert_ne!(knob.item(&row()), knob.item(&other));
}
