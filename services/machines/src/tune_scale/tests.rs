use super::*;

/// SHOT's pitch: 0 to 127 units, neutral 64.
const SHOT: TuneScale = TuneScale::new(0, 127 * 256);

#[test]
fn the_neutral_is_the_neutral_in_both_units() {
    assert_eq!(SHOT.to_declared(64 * 256), 64 * 256);
    assert_eq!(SHOT.to_stock(64 * 256), 64 * 256);
}

#[test]
fn one_semitone_is_eight_thirds_of_a_declared_unit() {
    // +1 semitone: 8/3 units
    assert_eq!(SHOT.to_declared(65 * 256), 64 * 256 + 683);
    assert_eq!(SHOT.to_declared(63 * 256), 64 * 256 - 683);
    // +3 semitones are exactly 8 units
    assert_eq!(SHOT.to_declared(67 * 256), 72 * 256);
}

#[test]
fn a_whole_semitone_comes_back_from_the_declared_word() {
    for semitone in -24..=23 {
        let stock = (64 + semitone) * 256;
        assert_eq!(SHOT.to_stock(SHOT.to_declared(stock)), stock, "{semitone}");
    }
}

#[test]
fn the_stock_ends_clamp_into_the_declared_range() {
    // the stock row spans 4 to 124: +-60 semitones, well past the declared -24 to +23.6
    assert_eq!(SHOT.to_declared(4 * 256), 0);
    assert_eq!(SHOT.to_declared(124 * 256), 127 * 256);
    // the declared ends map to stock words inside the stock row
    assert_eq!(SHOT.to_stock(0), 64 * 256 - 24 * 256);
    assert_eq!(SHOT.to_stock(127 * 256), 64 * 256 + (63 * 256 * 3 + 4) / 8);
}
