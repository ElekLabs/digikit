use super::*;
use crate::test_lock::LOCK;
use core::ptr::addr_of_mut;
use dkrt_abi::module::ENTRY_MAGIC;

/// Test only: the module of record `rec` in a host entry that the resident's index holds (the entry is made when the slot is empty; the memory is leaked, so a stale pointer
/// of a finished test stays readable). A test that used to write `State::modules` writes this.
pub(crate) fn host_module(rec: usize) -> &'static mut Module {
    unsafe {
        if ModuleEntries::get(rec).is_none() {
            // the index holds records (the entry first): the package reads the fields behind it
            let record = crate::package::records::ModuleRecord::leaked_for_test(rec);
            (*addr_of_mut!(DKRT_INDEX))[rec] = record.entry_mut();
        }
        ModuleEntries::get(rec).unwrap().module_mut()
    }
}

#[test]
fn an_entry_in_the_index_is_found_by_number_and_an_empty_slot_is_not() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        assert!(ModuleEntries::get(2).is_none());
        host_module(2).used = 1;
        assert!(ModuleEntries::get(2).is_some());
        assert!(ModuleEntries::get(1).is_none());
        assert!(ModuleEntries::get(REC_CEIL).is_none(), "past the table");
        assert!(ModuleEntries::loaded(2).is_some());
    }
}

#[test]
fn a_module_that_is_not_in_use_is_not_loaded() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        host_module(0).used = 0;
        assert!(ModuleEntries::get(0).is_some());
        assert!(ModuleEntries::loaded(0).is_none(), "an image-less record is no loaded module");
    }
}

#[test]
fn a_module_that_was_just_unloaded_is_still_named_for_a_fault_record() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let m = host_module(5);
        m.used = 0;
        m.name[..4].copy_from_slice(b"gone");
        assert!(ModuleEntries::loaded(5).is_none());
        let named = ModuleEntries::named(5).expect("the entry stays after the unload");
        assert_eq!(&named.name[..4], b"gone");
        assert!(ModuleEntries::named(6).is_none(), "no entry, no name");
    }
}

#[test]
fn an_entry_that_lost_its_magic_is_no_entry() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        host_module(3).used = 1;
        ModuleEntries::get(3).unwrap().clear_magic();
        assert!(ModuleEntries::get(3).is_none());
        assert!(ModuleEntries::loaded(3).is_none());
        // the slot still holds the address: a stale one that the magic catches
        let at = (*addr_of_mut!(DKRT_INDEX))[3];
        assert_eq!(*(at as *const u32), 0);
        assert_ne!(*(at as *const u32), ENTRY_MAGIC);
    }
}

#[test]
fn the_menu_holds_are_read_from_the_entry() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        host_module(4);
        assert!(!ModuleEntries::menus_held(4));
        ModuleEntries::get(4).unwrap().hold_menu();
        assert!(ModuleEntries::menus_held(4));
        assert!(!ModuleEntries::menus_held(REC_CEIL), "past the table");
    }
}
