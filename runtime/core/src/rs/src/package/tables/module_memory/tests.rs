use super::*;

#[test]
fn a_word_is_in_a_module_when_it_lies_in_the_range_of_a_record_in_use() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        crate::package::records::test_module(2).used = 1;
        crate::package::records::test_module(2).base = 0x4000;
        crate::package::records::test_module(2).size = 0x100;
    }
    let m = ResidentModules;
    assert!(m.holds(0x4000) && m.holds(0x40ff));
    assert!(
        !m.holds(0x3fff) && !m.holds(0x4100),
        "the edges are outside"
    );
    unsafe { crate::package::records::test_module(2).used = 0 };
    assert!(!m.holds(0x4000), "a record not in use holds nothing");
}
