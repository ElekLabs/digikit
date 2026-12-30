use super::Coverage;

#[test]
fn records_only_inside_ranges_and_start_clears() {
    let mut c = Coverage::default();
    assert!(!c.active());
    c.start(&[(0x100, 0x200), (0x300, 0x300), (0x500, 0x400)]);
    assert_eq!(c.ranges(), &[(0x100, 0x200)]);
    c.record(0xfe);
    c.record(0x100);
    c.record(0x1fe);
    c.record(0x200);
    c.record(0x100);
    assert_eq!(c.hits(), vec![0x100, 0x1fe]);
    c.start(&[(0x100, 0x200)]);
    assert!(c.hits().is_empty());
    c.stop();
    assert!(!c.active());
}
