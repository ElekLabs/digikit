//! `alloc_tail`: the top of the highest fitting free block, coalescing on free, exact fit and no fit.
use super::*;
use crate::fake_platform::test_arena::TestArena;

#[test]
fn a_tail_block_comes_from_the_top_and_leaves_the_low_free_space_in_one_piece() {
    let _arena = TestArena::lock();
    unsafe {
        init();
        let (_, largest0) = stats();
        let low = alloc(64);
        let top = alloc_tail(64);
        assert!(!top.is_null());
        assert!(top.get() > low.get(), "the tail block sits above the low one");
        let hi_arena = bounds().1;
        assert_eq!(top.get() + 64, hi_arena, "it ends at the arena's end");
        assert!(free(top) && free(low));
        assert_eq!(stats(), (stats().0, largest0), "both gone: one free block again");
    }
}

#[test]
fn a_freed_tail_block_coalesces_with_the_free_space_below() {
    let _arena = TestArena::lock();
    unsafe {
        init();
        let before = stats();
        let a = alloc_tail(100);
        let b = alloc_tail(200);
        assert!(b.get() < a.get());
        // free the lower one first, then the upper: both merge back into the one block
        assert!(free(b) && free(a));
        assert_eq!(stats(), before);
    }
}

#[test]
fn a_tail_block_fills_the_free_block_exactly_when_the_rest_is_too_small_to_keep() {
    let _arena = TestArena::lock();
    unsafe {
        init();
        let (_, largest) = stats();
        // the whole free block: nothing is left to keep
        let whole = alloc_tail(largest);
        assert!(!whole.is_null());
        assert_eq!(stats(), (0, 0));
        assert!(alloc_tail(16).is_null(), "no fit");
        assert!(free(whole));
        assert_eq!(stats().1, largest);
    }
}

#[test]
fn the_highest_block_that_fits_is_the_one_cut() {
    let _arena = TestArena::lock();
    unsafe {
        init();
        // free list: a hole below (64) and the big block above
        let hole = alloc(64);
        let keep = alloc(64);
        assert!(free(hole));
        let t = alloc_tail(32);
        assert!(t.get() > keep.get(), "the hole below is not used when the top fits");
        let low = alloc(16);
        assert_eq!(low.get(), hole.get(), "`alloc` still takes the first fit, the hole");
    }
}
