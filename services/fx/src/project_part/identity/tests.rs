use super::*;

#[test]
fn the_key_is_the_fnv_1a_of_the_module_id_a_colon_and_the_effect_id_in_decimal() {
    // FNV-1a 32 of "a/b:12", computed by hand over the bytes
    let mut h: u32 = 0x811c_9dc5;
    for b in b"a/b:12" {
        h = (h ^ u32::from(*b)).wrapping_mul(0x0100_0193);
    }
    assert_eq!(key_of(b"a/b", 12), h);
    assert_ne!(key_of(b"a/b", 12), key_of(b"a/b", 13));
    assert_ne!(key_of(b"a/b", 0), key_of(b"a/c", 0));
}
