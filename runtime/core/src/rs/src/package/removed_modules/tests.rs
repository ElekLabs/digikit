use super::*;

#[test]
fn a_row_saved_unticked_is_a_removal_and_a_tick_takes_it_back() {
    let _lock = crate::test_lock::lock_shared_with_package();
    unsafe {
        open_for(1);
        edited(b"modules/a.dkm", false);
        assert!(holds(b"modules/a.dkm"));
        edited(b"modules/a.dkm", true);
        assert!(!holds(b"modules/a.dkm"));
        open_for(0);
    }
}

/// A host's SELECT and a restart: the boot's selection takes back the removal of a module that is in it, and no other.
#[test]
fn the_selection_a_boot_loads_takes_its_removals_back() {
    let _lock = crate::test_lock::lock_shared_with_package();
    let mut record = dkrt_sdk::sel::Record::empty();
    record.count = 1;
    record.paths[0][..13].copy_from_slice(b"modules/a.dkm");
    unsafe {
        open_for(1);
        remove(b"modules/a.dkm");
        remove(b"modules/b.dkm");
        selected(&dkrt_abi::boot_paths::BootPaths::of_head(&record));
        assert!(!holds(b"modules/a.dkm"));
        assert!(holds(b"modules/b.dkm"));
        open_for(0);
    }
}
