use super::*;
use core::mem::{align_of, size_of};

#[test]
fn the_entry_is_the_sum_of_its_fields_on_every_target() {
    assert_eq!(size_of::<ModuleEntry>(), ENTRY_BYTES);
    assert_eq!(ENTRY_BYTES, 192);
    // a word is 2-aligned on the ColdFire, 4 on the host: the one rule is the type's own
    assert!(align_of::<ModuleEntry>() == 2 || align_of::<ModuleEntry>() == 4);
}

#[test]
fn the_magic_is_the_first_word() {
    let e = ModuleEntry::new();
    let first = unsafe { *(&e as *const ModuleEntry as *const u32) };
    assert_eq!(first, ENTRY_MAGIC);
}

#[test]
fn a_new_entry_is_live_unused_and_selected() {
    let e = ModuleEntry::new();
    assert!(e.is_live());
    assert_eq!(e.module().used, 0);
    assert_eq!(e.row(), &BootRow::SELECTED);
    assert_eq!((e.menu(), e.menu_objs(), e.runtime()), (0, 0, 0));
}

#[test]
fn a_demoted_entry_keeps_the_name_the_path_and_the_row_and_loses_the_image() {
    let mut e = ModuleEntry::new();
    {
        let m = e.module_mut();
        m.used = 1;
        m.name[..4].copy_from_slice(b"a/b\0");
        m.version = 7;
        m.base = 0x1000;
        m.size = 0x200;
        m.fini = 0x1008;
    }
    e.path_mut()[..9].copy_from_slice(b"modules/a");
    e.set_menu(0x1100);
    e.set_runtime(0x0e01);
    let row = {
        let mut r = BootRow::SELECTED;
        r.planned(crate::plan::Verdict::Accepted);
        r.init();
        r.finished(dkrt_sdk::OK);
        r.set_name(b"a.dkm");
        r.set_boot_path(0xbeef);
        r
    };
    e.set_row(&row);
    let d = e.demoted();
    assert!(d.is_live());
    assert_eq!(
        (
            d.module().used,
            d.module().base,
            d.module().size,
            d.module().fini,
            d.module().version
        ),
        (0, 0, 0, 0, 0)
    );
    assert_eq!(&d.module().name[..4], b"a/b\0");
    assert_eq!(&d.path()[..9], b"modules/a");
    assert_eq!((d.menu(), d.menu_objs()), (0, 0));
    assert_eq!(d.row().state(), dkrt_sdk::STATE_UNLOADED);
    assert_eq!(
        (&d.row().name()[..6], d.row().boot_path()),
        (&b"a.dkm\0"[..], 0xbeef)
    );
    // a module that did not finish loading keeps the state it had
    let mut failed = ModuleEntry::of_row(&BootRow::SELECTED);
    failed.row_mut().restart();
    assert_eq!(failed.demoted().row().state(), dkrt_sdk::STATE_INIT);
}

#[test]
fn clearing_the_magic_makes_a_stale_pointer_fail() {
    let mut e = ModuleEntry::new();
    e.clear_magic();
    assert!(!e.is_live());
}

#[test]
fn a_menu_address_starts_the_menu_holds_at_zero_and_holds_stop_at_zero() {
    let mut e = ModuleEntry::new();
    e.hold_menu();
    e.hold_menu();
    assert_eq!(e.menu_objs(), 2);
    e.set_menu(0x1234);
    assert_eq!((e.menu(), e.menu_objs()), (0x1234, 0));
    e.release_menu();
    assert_eq!(
        e.menu_objs(),
        0,
        "a release after a load into the record changes nothing"
    );
    e.hold_menu();
    e.release_menu();
    assert_eq!(e.menu_objs(), 0);
}

#[test]
fn an_entry_fits_when_it_is_aligned_and_whole_inside_the_arena() {
    let (lo, hi) = (0x4000_0000u32, 0x4000_1000u32);
    let size = ENTRY_BYTES as u32;
    assert!(ModuleEntry::fits(lo, lo, hi));
    assert!(ModuleEntry::fits(hi - size, lo, hi));
    assert!(
        !ModuleEntry::fits(hi - size + 4, lo, hi),
        "its end is past the arena"
    );
    assert!(!ModuleEntry::fits(lo - 4, lo, hi), "below the arena");
    assert!(!ModuleEntry::fits(lo + 1, lo, hi), "not aligned");
    assert!(!ModuleEntry::fits(0, lo, hi), "null");
    assert!(!ModuleEntry::fits(lo, 0, 0), "no arena claimed");
    assert!(
        !ModuleEntry::fits(lo, lo, lo + size - 4),
        "an arena too small for one"
    );
    assert!(!ModuleEntry::fits(0xffff_fff0, lo, hi), "no wrap");
}
