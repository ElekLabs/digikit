//! The format of fx's record part, and the reading of it. Nothing here changes a byte.
//!
//! ```text
//! part  = u8 version (1) | entry*            (empty bytes: the project holds no values)
//! entry = u32 key | u8 known | u8 n | 8 x u16 defaults | n x (u8 kit | u8 mask | m x u16)       big-endian
//! ```
//! Entries are sorted by key. Bit `w` of `known` says that the entry knows word `w`: some version of the effect had it, and its default and its saved values stay in the entry when a
//! module update removes the knob (the knob that comes back finds them; a knob that is new gets the effect's own default). Bit `w` of `mask` (a subset of `known`) says that word `w` of
//! the kit differs from the entry's default `w`; the `m` values (the bits set, 1 to 8) follow in bit order. A kit whose words all equal the defaults is not listed; kits are listed by
//! index (0 to 127), in rising order. The entry holds the defaults at save time, so a module update that changes its defaults does not change the sound of a saved project.
//!
//! Size: 1 byte for the part, 22 for each entry and `2 + 2m` for each listed kit (4 bytes for one turned knob, 18 for all eight). One effect in all 128 kits, all words different: 2327.
//! Three of them: 6979. Typical, ten kits with two knobs each: 83. One knob in one kit: 27. A placed effect that nothing was turned on: 23 (22 more for each further one).
use super::kit_words::{Words, PROJECT_KITS};
use crate::image::WORDS;

// `known` and each `mask` are one byte.
const _: () = assert!(WORDS == 8);

pub(crate) const VERSION: u8 = 1;
/// Bytes of an entry before its kits.
pub(crate) const HEAD: usize = 4 + 1 + 1 + 2 * WORDS;

/// The bytes are not a part this code reads (malformed, or of a newer version). They are left as they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Foreign;

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?]))
}

/// A checked view of the bytes of a part.
pub(crate) struct PartBytes<'a> {
    bytes: &'a [u8],
}

impl<'a> PartBytes<'a> {
    /// Check all of `bytes`: the version, every entry whole, keys and kits in rising order, no byte left over.
    pub(crate) fn parse(bytes: &'a [u8]) -> Result<Self, Foreign> {
        if bytes.first().is_some_and(|v| *v != VERSION) {
            return Err(Foreign);
        }
        let part = PartBytes { bytes };
        let mut last: Option<u32> = None;
        let mut at = part.first();
        while at < bytes.len() {
            let e = Entry::parse(bytes, at)?;
            if last.is_some_and(|k| k >= e.key()) {
                return Err(Foreign);
            }
            last = Some(e.key());
            at += e.bytes.len();
        }
        Ok(part)
    }

    fn first(&self) -> usize {
        usize::from(!self.bytes.is_empty())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Where the entry of `key` is, or would go: its offset in the part, and the entry if it exists.
    pub(crate) fn find(&self, key: u32) -> (usize, Option<Entry<'a>>) {
        let mut at = self.first();
        while at < self.bytes.len() {
            let Ok(e) = Entry::parse(self.bytes, at) else {
                break;
            };
            if e.key() >= key {
                return (at, (e.key() == key).then_some(e));
            }
            at += e.bytes.len();
        }
        (at, None)
    }
}

/// One entry: the defaults and the kits of one effect.
#[derive(Clone, Copy)]
pub(crate) struct Entry<'a> {
    bytes: &'a [u8],
}

impl<'a> Entry<'a> {
    /// The entry at `at`, checked whole.
    pub(crate) fn parse(bytes: &'a [u8], at: usize) -> Result<Self, Foreign> {
        let b = bytes.get(at..).ok_or(Foreign)?;
        if b.len() < HEAD {
            return Err(Foreign);
        }
        let (known, n) = (b[4], usize::from(b[5]));
        if n > PROJECT_KITS {
            return Err(Foreign);
        }
        let mut p = HEAD;
        let mut prev: Option<u8> = None;
        for _ in 0..n {
            let (kit, mask) = (*b.get(p).ok_or(Foreign)?, *b.get(p + 1).ok_or(Foreign)?);
            if mask == 0
                || mask & !known != 0
                || usize::from(kit) >= PROJECT_KITS
                || prev.is_some_and(|q| q >= kit)
            {
                return Err(Foreign);
            }
            prev = Some(kit);
            p += 2 + 2 * mask.count_ones() as usize;
        }
        Ok(Entry {
            bytes: b.get(..p).ok_or(Foreign)?,
        })
    }

    pub(crate) fn key(&self) -> u32 {
        let b = self.bytes;
        u32::from_be_bytes([b[0], b[1], b[2], b[3]])
    }

    pub(crate) fn len(&self) -> usize {
        self.bytes.len()
    }

    /// The words the entry knows (bit `w`: word `w`).
    pub(crate) fn known(&self) -> u8 {
        self.bytes[4]
    }

    /// The defaults the entry was saved with (a word it does not know reads 0).
    pub(crate) fn defaults(&self) -> Words {
        let mut d = [0; WORDS];
        for (w, v) in d.iter_mut().enumerate() {
            *v = be16(self.bytes, 6 + 2 * w).unwrap_or(0);
        }
        d
    }

    /// The listed kits in rising order: kit, mask, and the values after the mask.
    pub(crate) fn kits(&self) -> impl Iterator<Item = (usize, u8, &'a [u8])> {
        let b = self.bytes;
        let mut p = HEAD;
        core::iter::from_fn(move || {
            let (kit, mask) = (*b.get(p)?, *b.get(p + 1)?);
            let m = 2 * mask.count_ones() as usize;
            let values = b.get(p + 2..p + 2 + m)?;
            p += 2 + m;
            Some((usize::from(kit), mask, values))
        })
    }

    /// Kit `kit` as listed: its mask and values.
    pub(crate) fn kit(&self, kit: usize) -> Option<(u8, &'a [u8])> {
        self.kits().find(|k| k.0 == kit).map(|k| (k.1, k.2))
    }

    /// The words of a listed kit: the saved value where the mask has the bit, else `defaults[w]` (the caller's, which it takes once for all words).
    pub(crate) fn values(mask: u8, values: &[u8], defaults: &Words) -> Words {
        let mut out = *defaults;
        let mut i = 0;
        for (w, v) in out.iter_mut().enumerate() {
            if mask & (1 << w) != 0 {
                *v = be16(values, 2 * i).unwrap_or(0);
                i += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
