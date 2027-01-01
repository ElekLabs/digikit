use super::*;

#[test]
fn a_word_is_the_low_bytes_of_four_samples() {
    let mut record = [0x55u8; 0xabc];
    put(&mut record, 1, 0x4433_2211);
    let changed = (0..record.len()).filter(|&i| record[i] != 0x55);
    // Row 0, channels 24 to 27: the third byte of each sample.
    assert!(changed.eq([28 + 74, 28 + 77, 28 + 80, 28 + 83]));
    assert_eq!(record[28 + 74], 0x11);
    assert_eq!(get(&record, 1), 0x4433_2211);
}

#[test]
fn words_go_on_in_the_next_row() {
    assert_eq!(byte_of(WORDS_PER_ROW, 0), byte_of(0, 0) + ROW_BYTES);
}

#[test]
fn a_who_byte_names_a_machine_row_or_an_effect_row_and_route() {
    assert_eq!(Who::of(0), Who::Unknown);
    assert_eq!(Who::of(0x0026_6220), Who::Unknown);
    assert_eq!(Who::of(1), Who::Machine { row: 0 });
    assert_eq!(Who::of(16), Who::Machine { row: 15 });
    assert_eq!(Who::of(17), Who::Effect { row: 0, route: 0 });
    assert_eq!(Who::of(20), Who::Effect { row: 1, route: 1 });
}

#[test]
fn the_fault_count_wraps_above_the_block_count() {
    assert_eq!(beat_byte(0x13, 2), 0x23);
    assert_eq!(beat_byte(0, 16), 0);
    assert_eq!(beat_byte(0, 17), 0x10);
}
