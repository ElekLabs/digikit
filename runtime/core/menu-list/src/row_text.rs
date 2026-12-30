//! [`RowText`]: the storage of one text of a page, ended by a NUL so that C reads it with no copy, and [`TextOut`], the one way text is written into it: by pieces, cut at the room.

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

    pub fn as_str(&self) -> &str {
        text_of(&self.bytes)
    }

    pub fn is_empty(&self) -> bool {
        self.bytes[0] == 0
    }

    /// The writer at the end of the text.
    pub fn out(&mut self) -> TextOut<'_> {
        TextOut::after(&mut self.bytes)
    }
}

fn length(bytes: &[u8]) -> usize {
    bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())
}

fn text_of(bytes: &[u8]) -> &str {
    core::str::from_utf8(&bytes[..length(bytes)]).unwrap_or("")
}

/// Appends to a NUL ended text in a borrowed buffer: one copy of the writing for every size of text.
pub struct TextOut<'a> {
    bytes: &'a mut [u8],
    at: usize,
}

impl<'a> TextOut<'a> {
    fn after(bytes: &'a mut [u8]) -> TextOut<'a> {
        let at = length(bytes);
        TextOut { bytes, at }
    }

    /// The bytes of `s` up to its first NUL.
    pub fn push(&mut self, s: &[u8]) -> &mut Self {
        for &b in s {
            if b == 0 || self.at + 1 >= self.bytes.len() {
                break;
            }
            self.bytes[self.at] = b;
            self.at += 1;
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
