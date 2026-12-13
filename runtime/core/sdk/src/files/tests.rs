use super::*;
#[test]
fn record_offsets_support_exact_foreign_copy_and_paths_are_not_truncated() {
    assert_eq!(core::mem::offset_of!(FileEntry, hash), 16);
    assert_eq!(core::mem::offset_of!(FileEntry, path), 48);
    let mut row = FileEntry::empty();
    row.path[..255].fill(0x80);
    assert_eq!(path_len(&row.path), Some(255));
    row.path[255] = b'x';
    assert_eq!(path_len(&row.path), None);
    for path in [
        b"a/../b\0".as_slice(),
        b"/a\0",
        b"a//b\0",
        b"a/\0",
        b"a\x7f\0",
    ] {
        assert_eq!(path_len(path), None);
    }
    assert_eq!(path_len(b"\0"), Some(0));
    assert_eq!(path_len(b"a/\x80\0"), Some(3));
}
