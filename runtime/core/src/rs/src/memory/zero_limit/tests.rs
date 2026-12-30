use super::ZeroLimit;

const MIB: u32 = 1 << 20;

fn zeroed(heap: u32, size: u32) -> bool {
    ZeroLimit::for_heap(heap).zeroes(0x4100_0000, size)
}

#[test]
fn a_request_is_zeroed_up_to_a_quarter_of_the_heap_and_not_beyond() {
    for heap in [32 * MIB, 16 * MIB] {
        let quarter = heap / 4;
        assert!(zeroed(heap, quarter - 1), "just under");
        assert!(zeroed(heap, quarter), "at the limit");
        assert!(!zeroed(heap, quarter + 1), "above");
        assert!(!zeroed(heap, heap / 2), "a half of the heap");
    }
}

#[test]
fn a_request_that_fits_one_heap_and_not_the_other_follows_the_heap() {
    let size = 6 * MIB;
    assert!(zeroed(32 * MIB, size));
    assert!(!zeroed(16 * MIB, size));
}

#[test]
fn an_unknown_heap_zeroes_every_request() {
    assert!(zeroed(0, 14_521_876));
    assert!(zeroed(0, u32::MAX));
}

#[test]
fn the_memory_stays_stock_while_off() {
    assert!(!ZeroLimit::OFF.zeroes(0x4100_0000, 16));
    assert!(!ZeroLimit::OFF.zeroes(0x4100_0000, 0));
}

#[test]
fn a_refused_request_is_left_alone() {
    assert!(!ZeroLimit::for_heap(32 * MIB).zeroes(0, 64));
    assert!(!ZeroLimit::for_heap(0).zeroes(0, 64));
}
