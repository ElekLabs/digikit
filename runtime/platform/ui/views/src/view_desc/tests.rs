use super::*;

/// Reads a buffer whose first word is `size` and whose other bytes are 0xFF.
fn read_with_size(size: u32) -> Result<ViewDesc, OpenError> {
    let mut buf = [0xFFu8; 2 * size_of::<ViewDesc>()];
    buf[..4].copy_from_slice(&size.to_ne_bytes());
    // SAFETY: the buffer is larger than any size the test names that is not refused, and the read stops at `size`.
    unsafe { ViewDesc::read(buf.as_ptr().cast()) }
}

#[test]
fn a_desc_of_the_version_1_size_is_accepted() {
    assert!(read_with_size(ViewDesc::SIZE_V1 as u32).is_ok());
}

#[test]
fn a_smaller_desc_is_refused() {
    assert!(matches!(
        read_with_size(ViewDesc::SIZE_V1 as u32 - 1),
        Err(OpenError::Desc)
    ));
}

#[test]
fn a_larger_desc_than_this_runtime_knows_is_refused() {
    assert!(matches!(
        read_with_size(ViewDesc::SIZE as u32 + 1),
        Err(OpenError::Desc)
    ));
}
