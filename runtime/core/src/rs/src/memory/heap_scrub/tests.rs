use super::*;
use crate::memory::fake_source::Ram;

const RAM: u32 = 0x4400_0000;
const BASE: u32 = RAM + 0x1000; // the heap's first block
const HEADS: u32 = RAM + 0x100; // the free-list heads, one word per order
const DESC: u32 = RAM; // the descriptor

fn w(a: u32, v: u32) {
    unsafe { core::ptr::write_volatile(DevAddr::new(a).ptr::<u32>(), v) }
}
fn r(a: u32) -> u32 {
    unsafe { core::ptr::read_volatile(DevAddr::new(a).ptr::<u32>()) }
}

/// A heap of 256 blocks of 16 bytes (max order 8) full of 0xa5, with no free block in any list.
fn dirty_heap() {
    w(DESC, 1);
    w(DESC + 4, BASE);
    w(DESC + 12, HEADS);
    w(DESC + 16, 8);
    w(DESC + 20, 256);
    for o in 0..9 {
        w(HEADS + 4 * o, u32::MAX);
    }
    for i in 0..(256 * 16 / 4) {
        w(BASE + 4 * i, 0xa5a5_a5a5);
    }
}

#[test]
fn free_blocks_read_zero_behind_their_links_and_used_blocks_keep_their_bytes() {
    let ram = Ram::at(RAM, 0x2000);
    ram.with(|| {
        dirty_heap();
        // free: index 4 (order 2, 64 bytes) -> index 8 (order 2), and index 32 (order 3, 128 bytes)
        w(HEADS + 4 * 2, 4);
        w(BASE + 16 * 4 + 8, 8);
        w(BASE + 16 * 8 + 8, u32::MAX);
        w(HEADS + 4 * 3, 32);
        w(BASE + 16 * 32 + 8, u32::MAX);
        let done = unsafe { HeapScrub::of(DevAddr::new(DESC)).expect("initialised").run() };
        assert_eq!(done, Scrubbed { blocks: 3, bytes: 48 + 48 + 112, cut: false });
        assert_eq!(r(BASE + 16 * 4 + 8), 8, "the links stay");
        assert_eq!(r(BASE + 16 * 4 + 16), 0);
        assert_eq!(r(BASE + 16 * 4 + 60), 0);
        assert_eq!(r(BASE + 16 * 32 + 124), 0);
        assert_eq!(r(BASE + 16 * 4 + 64), 0xa5a5_a5a5, "index 8 starts its own block: its links stay");
        assert_eq!(r(BASE + 16 * 12), 0xa5a5_a5a5, "a used block is not touched");
    });
}

#[test]
fn an_index_out_of_range_stops_the_walk() {
    let ram = Ram::at(RAM, 0x2000);
    ram.with(|| {
        dirty_heap();
        w(HEADS + 4 * 1, 2);
        w(BASE + 16 * 2 + 8, 9999);
        let done = unsafe { HeapScrub::of(DevAddr::new(DESC)).unwrap().run() };
        assert!(done.cut);
        assert_eq!(done.blocks, 1);
    });
}

#[test]
fn an_uninitialised_heap_is_left_alone() {
    let ram = Ram::at(RAM, 0x2000);
    ram.with(|| {
        dirty_heap();
        w(DESC, 0);
        assert!(unsafe { HeapScrub::of(DevAddr::new(DESC)) }.is_none());
    });
}
