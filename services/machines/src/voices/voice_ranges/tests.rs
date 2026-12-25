use super::*;

#[test]
fn a_machines_ranges_are_found_by_its_key_and_a_new_commit_replaces_them() {
    let mut d = VoiceRanges::new();
    assert_eq!(d.ranges(7), None);
    let mut r = [(0, 0xffff); 8];
    r[4] = (0x4000, 0x4000);
    d.set(7, r);
    assert_eq!(d.ranges(7), Some(r));
    assert_eq!(d.ranges(8), None);
    r[4] = (0, 0x7f00);
    d.set(7, r);
    assert_eq!(d.ranges(7), Some(r));
}
