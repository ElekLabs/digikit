use super::ModuleOwner;

#[test]
fn a_module_is_its_record_plus_one_in_one_byte() {
    assert_eq!(ModuleOwner::of_record(0).map(ModuleOwner::id), Some(1));
    assert_eq!(ModuleOwner::of_record(254).map(ModuleOwner::id), Some(255));
    assert_eq!(ModuleOwner::of_record(255), None);
    assert_eq!(ModuleOwner::of_record(usize::MAX), None);
}

#[test]
fn a_key_that_is_not_a_module_names_none_and_is_never_cut() {
    assert_eq!(ModuleOwner::from_key(0), None);
    assert_eq!(
        ModuleOwner::from_key(3).map(ModuleOwner::key),
        Some(3),
        "the key is the id"
    );
    // the address of core/ui's token, whose low byte is a valid id
    assert_eq!(ModuleOwner::from_key(0x4012_3401), None);
    assert_eq!(ModuleOwner::from_key(256), None);
}
