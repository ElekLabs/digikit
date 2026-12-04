//! The bytes of one row as the platform table takes them: the columns one after the other, big endian, built by a lowering and written by the owner of the table
//! (`table_add_at`), never by address. A [`ParamRow`] is a row of the parameter table with the registry row of `core/rows` behind it (the lowerings of `lib.rs`: `lower_param_row`,
//! `lower_fx_param_row`, `lower_send_param_row`); a [`TypeRow`] is a row of `machine_types` (the machine row of `core/rows` and the per-type tables behind it). A vacated row holds the table's
//! vacant value (the gap row, or the template row of its block), so there is no `reset`.

/// Bytes of the longest parameter row the lowering builds: a table row of 16 words (one more than the recipe has: a test's fake table has rows of 64 bytes, the devices' are 60 and 52) and the
/// registry row behind it of 8 words (the devices' has 7).
pub const ROW_MAX: usize = 96;

/// Bytes of the longest machine-type row: the machine row of 64 bytes and the columns the device has behind it (the names 12, the permission 4, the byte 1; on the peer-CPU device the
/// names 8, the page map 132 and three reverse maps of 40).
pub const TYPE_ROW_MAX: usize = 352;

/// `N` bytes of a row, of which `len` are the row: words and bytes are set at a place in the row, and a place past the row is ignored.
#[derive(Clone, Copy)]
pub struct RowBuf<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

/// A row of the parameter table and its registry row, as many words as the device's rows have (13 and 7 on the peer-CPU device, 15 and 7 on the others).
pub type ParamRow = RowBuf<ROW_MAX>;

/// Bytes of the longest page row: the firmware's is 84 bytes, a test's fake table has rows of 128.
pub const PAGE_ROW_MAX: usize = 128;

/// A row of `page_rows`: the page row of the firmware's page table, the name and title pointers, the knob codes and slots and the machine the page belongs to (84 bytes).
pub type PageRow = RowBuf<PAGE_ROW_MAX>;

/// A row of `machine_types`: the columns of the device's table one after the other.
pub type TypeRow = RowBuf<TYPE_ROW_MAX>;

impl<const N: usize> RowBuf<N> {
    /// A row of `len` zero bytes (at most `N`).
    pub fn zeroed(len: usize) -> RowBuf<N> {
        RowBuf {
            bytes: [0; N],
            len: if len > N { N } else { len },
        }
    }

    /// A row of `words` zero words (at most `N / 4`).
    pub fn new(words: usize) -> RowBuf<N> {
        RowBuf::zeroed(4 * words)
    }

    /// The row has `more` zero words behind the ones it has (up to `N / 4` in all): the registry row after the table row.
    pub fn grow(&mut self, more: usize) {
        let len = self.len + 4 * more;
        self.len = if len > N { N } else { len };
    }

    /// Word `i` (the bytes `4 i` to `4 i + 4`) is `v` (a word past the row is ignored).
    pub fn set(&mut self, i: usize, v: u32) {
        self.set_at(4 * i, &v.to_be_bytes());
    }

    /// The bytes from place `at` on are `b` (bytes past the row are ignored).
    pub fn set_at(&mut self, at: usize, b: &[u8]) {
        let mut j = 0;
        while j < b.len() {
            if at + j < self.len {
                self.bytes[at + j] = b[j];
            }
            j += 1;
        }
    }

    /// Word `i` (0 past the row).
    pub fn word(&self, i: usize) -> u32 {
        if 4 * i + 4 <= self.len {
            u32::from_be_bytes([
                self.bytes[4 * i],
                self.bytes[4 * i + 1],
                self.bytes[4 * i + 2],
                self.bytes[4 * i + 3],
            ])
        } else {
            0
        }
    }

    /// The bytes of the row: the strides of the table's columns together.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

impl<const N: usize> AsRef<[u8]> for RowBuf<N> {
    fn as_ref(&self) -> &[u8] {
        self.bytes()
    }
}

#[cfg(test)]
mod tests;
