//! The text section of a file: the strings that a list of scripts shows.

use crate::error::Error;
use crate::isa::MAX_CHOICE_BYTES;

/// Reads the section from its start. Each string ends with a zero byte.
pub(crate) struct Text<'a>(pub(crate) &'a [u8]);

impl<'a> Text<'a> {
    /// The next string of at most `max` bytes, without its zero byte.
    pub(crate) fn string(&mut self, max: usize) -> Result<&'a [u8], Error> {
        let len = self.0.iter().position(|&b| b == 0).ok_or(Error::BadFile)?;
        let (string, rest) = self.0.split_at_checked(len).ok_or(Error::BadFile)?;
        self.0 = rest.get(1..).ok_or(Error::BadFile)?;
        if len > max {
            return Err(Error::BadFile);
        }
        Ok(string)
    }

    pub(crate) fn byte(&mut self) -> Result<u8, Error> {
        let (&byte, rest) = self.0.split_first().ok_or(Error::BadFile)?;
        self.0 = rest;
        Ok(byte)
    }

    /// The next `count` choice names with their zero bytes. A name is not empty.
    pub(crate) fn choices(&mut self, count: u8) -> Result<&'a [u8], Error> {
        let from = self.0;
        for _ in 0..count {
            if self.string(MAX_CHOICE_BYTES)?.is_empty() {
                return Err(Error::BadFile);
            }
        }
        from.get(..from.len() - self.0.len()).ok_or(Error::BadFile)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
