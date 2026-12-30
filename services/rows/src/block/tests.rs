use super::*;
use crate::rows_info;
use dkrt_test_support::FakeCore;

/// A block is found by its owner number, not by its place; an owner the table does not have gives none.
#[test]
fn a_block_is_found_by_its_owner_number() {
    let mut core = FakeCore::new();
    let mut t = std::vec![0u32; w::WORDS];
    t[w::BLOCKS] = 2;
    // owner, first code, rows, template
    t[w::BLOCK_0..w::BLOCK_0 + 8].copy_from_slice(&[7, 100, 4, 0x75, 3, 120, 2, 0x44]);
    core.set_rows_info(t);
    unsafe {
        let inf = rows_info(&core);
        assert_eq!(
            block(inf, 3),
            Some(Block {
                first: 120,
                rows: 2,
                template: 0x44
            })
        );
        assert_eq!(block(inf, 7).map(|b| b.first), Some(100));
        assert_eq!(block(inf, 1), None);
    }
}
