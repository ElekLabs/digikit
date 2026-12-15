//! `keys::keys_of` is the helper over `CoreApi::header_items`: the keys of a (service, kind) among the `KEYS` items of the module at a selection index. Over the fake core, which
//! hands out the items a test set.
use dkrt_abi::core_api::{CoreApi, ItemsTooSmall};
use dkrt_abi::keys::keys_of;
use dkrt_test_support::FakeCore;

const SVC: u32 = 0x5356;

#[test]
fn keys_of_reads_the_group_of_a_kind_from_the_keys_items() {
    let core = FakeCore::new();
    core.set_keys(2, SVC, 1, &[11, 12]);
    core.set_keys(2, SVC, 2, &[21]);
    core.set_keys(3, SVC, 1, &[31]);
    let mut out = [0u32; 8];
    assert_eq!(keys_of(&core, 2, SVC, 1, &mut out), Ok(2));
    assert_eq!(out[..2], [11, 12]);
    assert_eq!(keys_of(&core, 2, SVC, 2, &mut out), Ok(1));
    assert_eq!(out[0], 21);
    // a kind the table does not list, a service it does not list, and a module with no table
    assert_eq!(keys_of(&core, 2, SVC, 9, &mut out), Ok(0));
    assert_eq!(keys_of(&core, 2, SVC + 1, 1, &mut out), Ok(0));
    assert_eq!(keys_of(&core, 4, SVC, 1, &mut out), Ok(0));
}

#[test]
fn a_keys_entry_up_to_the_largest_table_is_read_whole() {
    // 20 groups of 8 keys: 20 * (12 + 32) = 880 bytes of `KEYS` items, over half of the 896-byte table limit and well over the 512 bytes a copy once had
    let core = FakeCore::new();
    for kind in 0..20u32 {
        core.set_keys(1, SVC, kind, &[kind; 8]);
    }
    let mut out = [0u32; 8];
    assert_eq!(
        keys_of(&core, 1, SVC, 19, &mut out),
        Ok(8),
        "the last group"
    );
    assert_eq!(out, [19; 8]);
    assert_eq!(
        keys_of(&core, 1, SVC, 0, &mut out),
        Ok(8),
        "the first group"
    );
}

#[test]
fn a_tag_other_than_keys_is_copied_whole_and_a_small_buffer_is_told_apart_from_an_absent_tag() {
    let core = FakeCore::new();
    core.set_header_items(1, 19, 2, &[1, 2, 3, 4, 5, 6, 7, 8]);
    let mut out = [0u8; 8];
    assert_eq!(core.header_items(1, 19, &mut out), Ok(2));
    assert_eq!(out, [1, 2, 3, 4, 5, 6, 7, 8]);
    let mut small = [0u8; 7];
    assert_eq!(core.header_items(1, 19, &mut small), Err(ItemsTooSmall));
    assert_eq!(small, [0; 7], "nothing is written");
    assert_eq!(core.header_items(1, 20, &mut out), Ok(0), "an absent tag");
}
