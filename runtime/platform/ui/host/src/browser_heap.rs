//! The memory of the MODULES browser view for the C harness (tests/c/browser_fake.c): the host's heap behind the `dkm_*` symbols that the system package defines over the module arena.
//! It counts the blocks that are out, so a test sees a view that leaks.

use std::alloc::{alloc, dealloc, Layout};
use std::sync::atomic::{AtomicI64, Ordering};

/// What a block carries before the bytes the caller asked for: its size, kept to give the same layout back (16 keeps the block's own bytes aligned as the arena does).
const HEAD: usize = 16;

/// The tests of the harness run one at a time (`session()`), so one count serves them all.
static LIVE: AtomicI64 = AtomicI64::new(0);

unsafe fn heap_alloc(n: u32) -> *mut u8 {
    let size = HEAD + n as usize;
    let p = alloc(Layout::from_size_align(size, 16).expect("layout"));
    if p.is_null() {
        return p;
    }
    (p as *mut usize).write(size);
    LIVE.fetch_add(1, Ordering::Relaxed);
    p.add(HEAD)
}

unsafe fn heap_free(p: *mut u8) {
    if p.is_null() {
        return;
    }
    let base = p.sub(HEAD);
    let size = (base as *const usize).read();
    dealloc(base, Layout::from_size_align(size, 16).expect("layout"));
    LIVE.fetch_sub(1, Ordering::Relaxed);
}

dkrt_menu_list::export_c_api!(alloc: heap_alloc, free: heap_free);

/// Blocks handed out and not yet given back, (the tests read the difference).
#[no_mangle]
pub extern "C" fn bh_live() -> i64 {
    LIVE.load(Ordering::Relaxed)
}
