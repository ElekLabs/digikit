//! A source of the file's bytes.

/// A source of the file's bytes: a slice on a host, the store's sector reads on the device.
pub trait Bytes {
    /// The file's size in bytes.
    fn size(&self) -> u32;
    /// Fill `out` with the bytes at `at`; false when they cannot be read (past the end, a read error).
    fn read(&mut self, at: u32, out: &mut [u8]) -> bool;
}

impl Bytes for &[u8] {
    fn size(&self) -> u32 {
        <[u8]>::len(self) as u32
    }
    fn read(&mut self, at: u32, out: &mut [u8]) -> bool {
        let at = at as usize;
        match at.checked_add(out.len()) {
            Some(end) if end <= <[u8]>::len(self) => {
                out.copy_from_slice(&self[at..end]);
                true
            }
            _ => false,
        }
    }
}
