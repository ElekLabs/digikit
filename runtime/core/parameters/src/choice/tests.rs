use super::is_choice;

#[test]
fn a_list_and_a_picker_are_choices_and_a_number_is_none() {
    for (row, glyph, choice) in [
        (0, 0, false),
        (1, 0, false),
        (2, 0, false),
        (4, 0, false),
        (3, 0, true),
        (5, 0, true),
        (6, 0, true),
        (0, 1, false),
        (0, 2, true),
    ] {
        assert_eq!(is_choice(row, glyph), choice, "row {row}, glyph {glyph}");
    }
}
