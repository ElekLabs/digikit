//! A module's bss against the real module arena: the loader's blocks come from `arena.rs` over a `TestArena`, not from the fake card.
use super::*;
use crate::fake_platform::test_arena::TestArena;
use dkrt_sdk::ARENA_BYTES;

/// Load the module file with `bss` bytes of bss into an empty arena: the status, the arena's free bytes before and after, and whether record 0 is used.
unsafe fn load_with_bss(bss: u32) -> (i32, u32, u32, bool) {
    let _arena = TestArena::lock();
    let mut file = module_file();
    put(&mut file, dkheader::H_BSS, bss);
    seal(&mut file);
    let mut l = loader_of(Init::Ok, file);
    l.m.arena = true;
    crate::arena::init();
    let free = crate::package::resident::arena::stats().0;
    let status = l.load(PATH.as_ptr());
    let used = crate::package::records::module(0).used != 0;
    (
        status,
        free,
        crate::package::resident::arena::stats().0,
        used,
    )
}

/// A bss that fits takes arena bytes; one of the whole arena passes the file check and finds no block (`E_NOMEM`); one above the arena is a damaged file (`E_FORMAT`).
#[test]
fn a_bss_as_large_as_the_arena_is_e_nomem_and_one_above_it_is_e_format() {
    let arena = ARENA_BYTES as u32;
    unsafe {
        let (status, before, after, _) = load_with_bss(arena / 2);
        assert_eq!(status, OK);
        assert!(
            before - after >= arena / 2,
            "the block of the module comes from the arena"
        );
        for (bss, want) in [(arena, E_NOMEM), (arena + 4, E_FORMAT)] {
            let (status, before, after, used) = load_with_bss(bss);
            assert_eq!(status, want, "bss {bss}");
            assert_eq!(after, before, "bss {bss}: no arena block");
            assert!(!used, "bss {bss}");
        }
    }
}
