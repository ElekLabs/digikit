use super::*;

#[test]
fn the_bytes_of_a_map_and_the_missing_rows_come_back_the_same() {
    let mut map = [0u32; MAP_N];
    map[0] = 0x00aa_0007;
    map[MAP_N - 1] = 0x00bb_0009;
    let mut out = [0u8; BYTES];
    assert_eq!(Carry::encode(&map, 0b101, &mut out), BYTES);
    assert_eq!(Carry::decode(&out), Some((map, 0b101)));
}

#[test]
fn bytes_of_another_length_or_with_a_row_past_the_machine_rows_are_refused() {
    let mut out = [0u8; BYTES];
    Carry::encode(&[0; MAP_N], 0, &mut out);
    assert_eq!(Carry::decode(&out[..BYTES - 1]), None);
    let mut long = [0u8; BYTES + 1];
    long[..BYTES].copy_from_slice(&out);
    assert_eq!(Carry::decode(&long), None);
    if MAX_MACH < 32 {
        Carry::encode(&[0; MAP_N], 1 << MAX_MACH, &mut out);
        assert_eq!(Carry::decode(&out), None);
    }
}

#[test]
fn a_kept_map_is_taken_once() {
    let mut c = Carry::new();
    assert_eq!(c.take(), None);
    let mut map = [0u32; MAP_N];
    map[2] = 5;
    c.keep(map);
    assert_eq!(c.take(), Some(map));
    assert_eq!(c.take(), None);
}
