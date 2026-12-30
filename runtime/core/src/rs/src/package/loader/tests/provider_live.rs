//! The provider record's `live` state (`ProvRec::bring_up`, `ProvRec::take_down`): the row that answers commands and the entry that answers queries are made and withdrawn together.
use super::*;
use dkheader::name_hash;

/// The version the test service provides, as `provider_reload` writes it.
const VERSION: u32 = 0x000802;

/// A booted service (provider record 0) with its live state set to `live`: `None` for down, `Some(entry)` for up with that query entry.
unsafe fn service_with(
    live: Option<u32>,
) -> (
    Fake,
    Box<crate::package::lifecycle::Rt<FakePlatform, FakeImages, FakeRegistry>>,
) {
    let l = provider_reload::up();
    let (mut l, rt) = l;
    match live {
        Some(entry) => l.provs[0].bring_up(entry),
        None => l.provs[0].take_down(),
    }
    (l, rt)
}

#[test]
fn a_provider_brought_up_answers_queries_and_commands() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (l, _rt) = service_with(Some(0x4000));
        let name = name_hash(SVC);
        assert_eq!(l.resident_query(name, VERSION), Ok(0x4000));
        assert_eq!(l.resident_command(name, VERSION), Ok(()));
    }
}

#[test]
fn a_provider_taken_down_answers_neither_a_query_nor_a_command() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (l, _rt) = service_with(None);
        let name = name_hash(SVC);
        assert_eq!(l.resident_query(name, VERSION), Err(E_MISSING));
        assert_eq!(l.resident_command(name, VERSION), Err(E_MISSING));
    }
}

#[test]
fn a_provider_with_no_query_entry_answers_commands_only() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (l, _rt) = service_with(Some(0));
        let name = name_hash(SVC);
        assert_eq!(l.resident_query(name, VERSION), Err(E_MISSING));
        assert_eq!(l.resident_command(name, VERSION), Ok(()));
    }
}

#[test]
fn bringing_a_provider_up_twice_is_the_same_as_once_and_taking_it_down_withdraws_both() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let (mut l, _rt) = service_with(Some(0x4000));
        let name = name_hash(SVC);
        l.provs[0].bring_up(0x4000);
        assert_eq!(l.resident_query(name, VERSION), Ok(0x4000));
        assert_eq!(l.resident_command(name, VERSION), Ok(()));
        l.provs[0].take_down();
        l.provs[0].take_down();
        assert_eq!(l.resident_query(name, VERSION), Err(E_MISSING));
        assert_eq!(l.resident_command(name, VERSION), Err(E_MISSING));
    }
}
