use super::*;

const BASES: WindowBases = WindowBases {
    slots: 0x1000,
    area: 0x2000,
    rows: [0x3000, 0x4000],
};

#[test]
fn bytes_read_little_endian_and_unknown_bytes_stay_unknown() {
    let mut s = DspShadow::new(BASES);
    s.write(0, 16, &[0x0403_0201]);
    assert_eq!(
        s.read(0x2000, 6),
        [Some(1), Some(2), Some(3), Some(4), None, None]
    );
    // an unaligned read inside a known word, and one that straddles into an unknown one
    assert_eq!(s.read(0x2001, 2), [Some(2), Some(3)]);
    assert_eq!(s.read(0x2003, 2), [Some(4), None]);
    assert_eq!(s.word(0x2000), Some(0x0403_0201));
    assert_eq!(s.word(0x2002), None);
}

#[test]
fn a_later_write_to_a_word_replaces_it() {
    let mut s = DspShadow::new(BASES);
    s.write(1, 5, &[1]);
    s.write(1, 5, &[2]);
    assert_eq!(s.word(0x3000 + 20), Some(2));
}

#[test]
fn the_stats_window_has_no_memory_to_shadow() {
    let mut s = DspShadow::new(BASES);
    s.write(3, 0, &[1, 2, 3]);
    assert_eq!(s.word(0), None);
}

#[test]
fn the_state_an_effect_row_names_is_not_claimed_in_either_order() {
    let mut s = DspShadow::new(BASES);
    s.write(0, 16 + 4, &[0x77]); // the counter first, then the row that names it
    s.write(2, 2, &[0x2010]);
    assert_eq!(s.word(0x2010), None);
    s.write(0, 16 + 4, &[0x88]);
    assert_eq!(s.word(0x2010), None);
    assert_eq!(s.word(0x4000 + 8), Some(0x2010));
}

#[test]
fn the_state_round_trips() {
    let mut s = DspShadow::new(BASES);
    s.write(0, 16, &[1, 2]);
    s.write(2, 0, &[9, 8, 0x2200, 7]);
    let mut w = Writer::new();
    s.save(&mut w);
    let mut t = DspShadow::new(BASES);
    t.load(&mut Reader::new(&w.buf)).unwrap();
    assert_eq!(t.read(0x2000, 8), s.read(0x2000, 8));
    t.write(0, 16 + (0x2200 - 0x2000) / 4, &[5]);
    assert_eq!(
        t.word(0x2200),
        None,
        "the claim of the counter survives the snapshot"
    );
}
