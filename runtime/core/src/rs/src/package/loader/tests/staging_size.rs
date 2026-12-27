//! The loader's stage step of the device (`RealImages::stage`: the store's read of a file into the staging buffer) against the size of that buffer, over the fake card.
use super::*;
use crate::package::loader::RealImages;
use crate::store_tests::{pattern, upload, Fixture};
use dkrt_sdk::{E_TOO_BIG, STAGE_BYTES};

#[test]
fn a_file_of_the_staging_size_is_staged_whole_and_4_bytes_more_is_e_too_big() {
    let _card = Fixture::new();
    let exact = pattern(STAGE_BYTES, 7);
    assert_eq!(upload("cases/exact", &exact), OK);
    assert_eq!(upload("cases/over", &pattern(STAGE_BYTES + 4, 7)), OK);
    unsafe {
        let staged = RealImages
            .stage(b"cases/exact\0".as_ptr())
            .expect("the file of the buffer's size");
        assert_eq!(staged.size as usize, STAGE_BYTES);
        assert!(core::slice::from_raw_parts(staged.ptr, STAGE_BYTES) == exact);
        assert_eq!(
            RealImages.stage(b"cases/over\0".as_ptr()).err(),
            Some(E_TOO_BIG)
        );
    }
}
