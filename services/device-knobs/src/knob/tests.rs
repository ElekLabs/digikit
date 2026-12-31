use super::*;

#[test]
fn an_item_number_names_one_knob_and_back() {
    let knob = Knob::new(45, 39);
    assert_eq!(Knob::of_item(knob.item()), Some(knob));
    assert_eq!(Knob::of_item(0x1_0000), None);
}

#[test]
fn knobs_sort_as_their_item_numbers_do() {
    assert!(Knob::new(1, 200) < Knob::new(2, 0));
    assert!(Knob::new(1, 200).item() < Knob::new(2, 0).item());
}
