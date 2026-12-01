//! The `LABELS` entry: the four characters the menu shows for a pool of the file's service.

use crate::{table::tag, PackageHeader};

/// Bytes of one `LABELS` item.
pub const LABEL_BYTES: usize = 8;

/// One `LABELS` item: the 4 ASCII characters (space to tilde) the menu shows for the pool `name` of the file's service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label {
    pub name: u32,
    pub text: [u8; 4],
}

/// Whether the 4 characters of a `LABELS` item are all printable ASCII (space to tilde).
pub(crate) fn label_ok(t: &[u8; 4]) -> bool {
    let mut i = 0;
    while i < 4 {
        if t[i] < 0x20 || t[i] > 0x7e {
            return false;
        }
        i += 1;
    }
    true
}

impl<'a> PackageHeader<'a> {
    /// The `LABELS` items: the menu text of the service's pools.
    pub fn labels(&self) -> impl Iterator<Item = Label> + 'a {
        let me = *self;
        (0..self.count(tag::LABELS)).filter_map(move |i| {
            let (_, b) = me.entry(tag::LABELS)?;
            let c: &[u8; LABEL_BYTES] = b
                .get(LABEL_BYTES * i..LABEL_BYTES * (i + 1))?
                .try_into()
                .ok()?;
            Some(Label {
                name: u32::from_be_bytes([c[0], c[1], c[2], c[3]]),
                text: [c[4], c[5], c[6], c[7]],
            })
        })
    }
}

#[cfg(test)]
mod tests;
