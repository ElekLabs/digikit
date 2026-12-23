use crate::{Category, ModuleEntry, Pending, Status};

fn entry() -> ModuleEntry<'static> {
    ModuleEntry::new("a/b", "b", Category::OTHER)
}

#[test]
fn a_module_too_big_says_so_before_anything_else() {
    let mut e = entry();
    e.loaded = true;
    e.pending = Pending::Unload;
    e.too_big = true;
    assert_eq!(e.status(), Some(Status::TooBig));
}

#[test]
fn a_pending_change_is_said_before_loaded_and_a_plain_module_has_none() {
    let mut e = entry();
    assert_eq!(e.status(), None);
    e.pending = Pending::Load;
    assert_eq!(e.status().map(Status::word), Some("WILL LOAD"));
    e.loaded = true;
    e.pending = Pending::Unload;
    assert_eq!(e.status().map(Status::word), Some("WILL UNLOAD"));
    e.pending = Pending::None;
    assert_eq!(e.status().map(Status::word), Some("LOADED"));
}

#[test]
fn the_check_is_on_for_a_loaded_module_unless_an_unload_is_pending() {
    let mut e = entry();
    assert!(!e.ticked());
    e.pending = Pending::Load;
    assert!(e.ticked());
    e.loaded = true;
    e.pending = Pending::None;
    assert!(e.ticked());
    e.pending = Pending::Unload;
    assert!(!e.ticked());
}

#[test]
fn the_c_word_is_the_word_ended_by_a_nul() {
    let p = Status::WillLoad.c_word();
    let bytes = unsafe { core::slice::from_raw_parts(p, "WILL LOAD".len() + 1) };
    assert_eq!(&bytes[..9], b"WILL LOAD");
    assert_eq!(bytes[9], 0);
}
