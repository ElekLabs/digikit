//! `RecordMask`: a set of module records, one bit for each record below `REC_CEIL`, in 32-bit words (a ColdFire word; no 64-bit shifts). The core hands one to a service
//! that checks its tables against the records in use (`Describe::table_check`), and the loader keeps the set of records with work pending. The width follows `REC_CEIL`: a
//! record past it is never in a set.

use crate::REC_CEIL;

const WORDS: usize = REC_CEIL.div_ceil(32);

/// A set of module records `0..REC_CEIL`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordMask {
    words: [u32; WORDS],
}

impl RecordMask {
    pub const EMPTY: RecordMask = RecordMask { words: [0; WORDS] };

    /// Put record `rec` in the set; a record at or past `REC_CEIL` is not a module record and changes nothing.
    pub fn insert(&mut self, rec: usize) {
        if rec < REC_CEIL {
            self.words[rec / 32] |= 1 << (rec % 32);
        }
    }

    /// Take record `rec` out of the set.
    pub fn remove(&mut self, rec: usize) {
        if rec < REC_CEIL {
            self.words[rec / 32] &= !(1 << (rec % 32));
        }
    }

    /// Whether record `rec` is in the set.
    pub fn contains(&self, rec: usize) -> bool {
        rec < REC_CEIL && self.words[rec / 32] & (1 << (rec % 32)) != 0
    }

    /// The lowest record in the set, if any.
    pub fn first(&self) -> Option<usize> {
        let mut w = 0;
        while w < WORDS {
            if self.words[w] != 0 {
                return Some(w * 32 + self.words[w].trailing_zeros() as usize);
            }
            w += 1;
        }
        None
    }

    pub fn is_empty(&self) -> bool {
        self.first().is_none()
    }
}

#[cfg(test)]
mod tests;
