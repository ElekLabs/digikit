use super::*;
use crate::fake_platform::address_map::AddressMap;

#[test]
fn the_table_is_in_the_order_of_the_list_with_the_hash_of_each_name() {
    // a shim has the device address that the host's map gives it
    let map = AddressMap::new();
    let _space = map.install();
    assert_eq!(SVC_IMPORTS.0.len(), SVC_COUNT);
    for (i, n) in SVC_NAMES.iter().enumerate() {
        assert_eq!(SVC_IMPORTS.0[i].hash, name_hash(n.as_bytes()), "{n}");
        assert!(!SVC_IMPORTS.0[i].addr.is_null());
        // each name finds its own entry through the C string the loader has
        let c = std::format!("{n}\0");
        assert_eq!(
            unsafe { svc_import_addr(c.as_ptr()) },
            DevAddr::of_fn(SVC_IMPORTS.0[i].addr as usize).get(),
            "{n}"
        );
    }
    // none of the module imports is here, so the order of the lookups does not matter
    for n in dkrt_sdk::api::BUILTIN_NAMES.iter() {
        assert!(!SVC_NAMES.contains(n), "{n} is in both tables");
    }
    assert!(
        SVC_NAMES.contains(&"dk_provider_declare_row")
            && SVC_NAMES.contains(&"dkc_panic")
            && SVC_NAMES.contains(&"dk_service_declare_patch")
    );
    // the list is the one source of the table (a method added to it is checked by the loop above); the count is no pin
}

#[test]
fn a_name_resolves_to_its_shim_and_an_unknown_name_to_zero() {
    let map = AddressMap::new();
    let _space = map.install();
    unsafe {
        assert_eq!(
            svc_import_addr(b"dkc_device_id\0".as_ptr()),
            DevAddr::of_fn(shims::dkc_device_id as usize).get()
        );
        assert_eq!(svc_import_addr(b"dkc_nothing\0".as_ptr()), 0);
        assert_eq!(
            svc_import_addr(b"dk_alloc\0".as_ptr()),
            0,
            "the module imports are the other table's"
        );
    }
}
