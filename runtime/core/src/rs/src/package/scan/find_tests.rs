use super::*;

#[test]
fn only_a_module_record_that_is_in_use_has_a_path() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    unsafe {
        records::test_module(1);
        records::index().get(1).unwrap().entry_mut().path_mut()[..9]
            .copy_from_slice(b"modules/a");
        records::test_module(1).used = 0;
        assert!(module_path(2).is_null(), "a record that holds no module");
        records::test_module(1).used = 1;
        let p = module_path(2);
        assert!(!p.is_null());
        assert_eq!(core::slice::from_raw_parts(p, 9), b"modules/a");
        records::test_module(1).used = 2;
        assert!(
            !module_path(2).is_null(),
            "a module whose DSP part still loads is loaded"
        );
        assert!(module_path(0).is_null(), "owner 0 is no record");
        assert!(
            module_path((REC_CEIL + 1) as u8).is_null(),
            "a service file's record is no content module"
        );
        records::test_module(1).used = 0;
    }
}
