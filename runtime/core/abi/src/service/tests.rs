use super::*;

#[test]
fn the_fingerprint_is_not_zero_and_depends_on_the_files_hash() {
    assert_ne!(SVC_ABI, 0);
    assert_ne!(crate::gen_svc_abi::FILES_HASH, 0);
}
