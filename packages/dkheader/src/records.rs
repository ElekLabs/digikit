//! The record items of a service module: `KINDS` (the record kinds it owns) and `PAYLOADS` (the bodies the file carries for services to install).

use crate::{table::tag, PackageHeader};

/// Bytes of one `PAYLOADS` item.
pub const PAYLOAD_BYTES: usize = 16;
/// Most `PAYLOADS` items of one file (the loader refuses more with `E_FORMAT`).
pub const MAX_PAYLOADS: usize = 8;

/// One `KINDS` item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindDecl {
    pub kind: u32,
    pub len: u32,
    pub entry: u32,
}

/// One `PAYLOADS` item: a body in the file that the service `service` (name hash) installs for the module, as its local kind `kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Payload {
    pub service: u32,
    pub kind: u16,
    /// The body's offset in the file and its length.
    pub offset: u32,
    pub bytes: u32,
}

impl<'a> PackageHeader<'a> {
    pub fn kinds(&self) -> impl Iterator<Item = KindDecl> + 'a {
        let me = *self;
        (0..self.count(tag::KINDS)).filter_map(move |i| {
            me.words(tag::KINDS, i).map(|w| KindDecl {
                kind: w.0,
                len: w.1,
                entry: w.2,
            })
        })
    }

    /// How many `PAYLOADS` items the table has.
    pub fn payload_count(&self) -> usize {
        self.count(tag::PAYLOADS)
    }

    /// `PAYLOADS` item `i`; `None` outside the entry. (A plain index read: the runtime calls it.)
    pub fn payload(&self, i: usize) -> Option<Payload> {
        let (n, b) = self.entry(tag::PAYLOADS)?;
        if i >= n {
            return None;
        }
        let c: &[u8; PAYLOAD_BYTES] = b
            .get(PAYLOAD_BYTES * i..PAYLOAD_BYTES * (i + 1))?
            .try_into()
            .ok()?;
        Some(Payload {
            service: u32::from_be_bytes([c[0], c[1], c[2], c[3]]),
            kind: u16::from_be_bytes([c[4], c[5]]),
            offset: u32::from_be_bytes([c[8], c[9], c[10], c[11]]),
            bytes: u32::from_be_bytes([c[12], c[13], c[14], c[15]]),
        })
    }

    /// The `PAYLOADS` items, in table order.
    pub fn payloads(&self) -> impl Iterator<Item = Payload> + 'a {
        let me = *self;
        (0..self.payload_count()).filter_map(move |i| me.payload(i))
    }
}

#[cfg(test)]
mod tests;
