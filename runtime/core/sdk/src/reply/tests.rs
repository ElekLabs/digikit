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
