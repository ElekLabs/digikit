use super::*;

/// A logical key maps to the device's panel code and back; a key the device lacks, `DK_KEY_NONE` and a number past the table are 0.
#[test]
fn a_profile_maps_logical_keys_to_panel_codes_and_back() {
    let mut p = crate::profiles::ALL[0];
    p.key_codes = [0; KEY_SLOTS];
    p.key_codes[3] = 16;
    p.key_codes[5] = 10;
    assert_eq!((p.key_code(3), p.key_code(5)), (16, 10));
    assert_eq!((p.logical_key(16), p.logical_key(10)), (3, 5));
    // the device has no key 4; code 0 is no key; a number past the table has no code
    assert_eq!(
        (p.key_code(4), p.key_code(0), p.key_code(KEY_SLOTS as u32)),
        (0, 0, 0)
    );
    assert_eq!((p.logical_key(0), p.logical_key(99)), (0, 0));
}

/// Entries are found by hash; a missing hash, another magic, no table and a count that is too big give null.
#[test]
fn the_info_table_is_searched_by_name_hash() {
    let a = [7u32; 4];
    let b = [9u32; 2];
    // an address is 32 bits in the image; on the host compare the low word the table holds
    let low = |p: &[u32]| p.as_ptr() as usize as u32;
    let table = [
        INFO_MAGIC,
        2,
        0x1111,
        low(&a),
        INFO_KIND_SLOT,
        0x2222,
        low(&b),
        0,
    ];
    unsafe {
        assert_eq!(info_find(table.as_ptr(), 0x1111) as usize as u32, low(&a));
        assert_eq!(info_find(table.as_ptr(), 0x2222) as usize as u32, low(&b));
        assert!(info_find(table.as_ptr(), 0x3333).is_null());
        // only a slot entry is a slot
        assert_eq!(
            info_find_slot(table.as_ptr(), 0x1111) as usize as u32,
            low(&a)
        );
        assert!(
            info_find_slot(table.as_ptr(), 0x2222).is_null(),
            "a data entry is not a slot"
        );
        let other = [0x1234_5678u32, 1, 0x1111, 0, 1];
        assert!(info_find(other.as_ptr(), 0x1111).is_null());
        assert!(info_find(core::ptr::null(), 0x1111).is_null());
        let big = [INFO_MAGIC, dkheader::INFO_MAX + 1];
        assert!(info_find(big.as_ptr(), 0x1111).is_null());
    }
}
