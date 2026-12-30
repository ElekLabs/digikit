use super::*;

/// A file under 64 bytes has no head, and no sector is read for it (the host has no card: a read would not be answered).
#[test]
fn a_file_under_64_bytes_has_no_head() {
    for size in [0, 1, 10, 63] {
        let f = File { first: 0, size, sha: [0; 32] };
        let mut head = [0xaau8; 64];
        assert_eq!(unsafe { read_head(&f, &mut head) }, Err(E_READ), "size {size}");
        assert_eq!(head, [0xaa; 64], "size {size}: nothing is written");
    }
}
