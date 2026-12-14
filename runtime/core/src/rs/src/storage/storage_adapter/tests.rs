use super::*;

#[test]
fn list_state_covers_both_routes_in_16_byte_units() {
    let n = list_state_bytes();
    assert!(n >= core::mem::size_of::<fwfs::Dt2List>());
    assert!(n >= core::mem::size_of::<StoreList>());
    assert_eq!(n % 16, 0);
    assert!(core::mem::align_of::<fwfs::Dt2List>() <= 16 && core::mem::align_of::<StoreList>() <= 16);
}
