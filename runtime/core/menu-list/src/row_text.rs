//! [`RowText`]: the text of one cell of a page, built by pieces into a fixed buffer and ended by a NUL, so that C reads it with no copy. Pieces past the room are cut.

#[cfg(test)]
mod tests;

/// `N` bytes of text, its NUL included.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowText<const N: usize> {
    bytes: [u8; N],
}

impl<const N: usize> RowText<N> {
    pub const EMPTY: RowText<N> = RowText { bytes: [0; N] };

    fn len(&self) -> usize {
        self.bytes.iter().position(|&b| b == 0).unwrap_or(N)
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len()]).unwrap_or("")
    }

    pub fn is_empty(&self) -> bool {
        self.bytes[0] == 0
    }

    pub fn push(&mut self, s: &[u8]) -> &mut Self {
        let mut at = self.len();
        for &b in s.iter().take_while(|&&b| b != 0) {
            if at + 1 >= N {
                break;
            }
            self.bytes[at] = b;
            at += 1;
        }
        self
    }

    pub fn put(&mut self, s: &str) -> &mut Self {
        self.push(s.as_bytes())
    }

    pub fn number(&mut self, n: u32) -> &mut Self {
        let mut digits = [0u8; 10];
        let mut k = digits.len();
        let mut n = n;
        loop {
            k -= 1;
            digits[k] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        self.push(&digits[k..])
    }

    /// `tenths` as `12.3`.
    pub fn tenths(&mut self, tenths: u32) -> &mut Self {
        self.number(tenths / 10).put(".").number(tenths % 10)
    }
}
