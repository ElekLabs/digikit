//! `Q_LIST`, the one operation of the query part that every service with item kinds answers (docs/plans/extensibility.md, section 3.2): the items a service holds, each with its
//! consumer. Operations 1 to 0xff belong to the contract, a service's own start at [`Q_OWN`].
//!
//! ```text
//! request: u16 local kind (0: every kind), u16 cursor (0: first)                     [ListRequest]
//! reply:   u16 next cursor (0xffff: end), u16 n, then n items, big-endian             [ListReply, ListItems]
//!          item: u32 key, u16 local kind, u16 body bytes, u8 consumer, 3 reserved, body padded to 4
//! ```
//!
//! `consumer` is the module record + 1 that holds the item, 0 when the service holds it. The cursor is the number of matching items the caller has seen: a service lists its items
//! in a stable order and [`ListReply::fill`] pages them once for every service.
use crate::provider::Status;
use dkrt_sdk::{E_CONTRACT, E_TOO_BIG};

/// The contract operation: list the items.
pub const Q_LIST: u32 = 1;
/// The first operation number a service may use for its own queries.
pub const Q_OWN: u32 = 0x100;
/// A kind local to the service that owns it (the `kind` of a `[[service.record]]`).
pub type LocalKind = u16;
/// The request kind that matches every kind.
pub const ANY_KIND: LocalKind = 0;
/// The next cursor of the last page.
pub const CURSOR_END: u16 = 0xffff;
/// Bytes of the request.
pub const REQUEST_BYTES: usize = 4;
const REPLY_HEADER: usize = 4;
const ITEM_HEADER: usize = 12;

/// The request of `Q_LIST`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListRequest {
    pub kind: LocalKind,
    pub cursor: u16,
}

impl ListRequest {
    /// The request in `req`. `E_CONTRACT` for fewer than four bytes.
    pub fn parse(req: &[u8]) -> Result<ListRequest, Status> {
        let b = req.get(..REQUEST_BYTES).ok_or(E_CONTRACT)?;
        Ok(ListRequest {
            kind: u16::from_be_bytes([b[0], b[1]]),
            cursor: u16::from_be_bytes([b[2], b[3]]),
        })
    }

    pub fn to_bytes(self) -> [u8; REQUEST_BYTES] {
        let k = self.kind.to_be_bytes();
        let c = self.cursor.to_be_bytes();
        [k[0], k[1], c[0], c[1]]
    }
}

/// One item of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListItem<'a> {
    pub key: u32,
    pub kind: LocalKind,
    pub consumer: u8,
    pub body: &'a [u8],
}

/// The reply of `Q_LIST` being written into the caller's buffer.
pub struct ListReply<'a> {
    out: &'a mut [u8],
    len: usize,
    n: u16,
}

impl<'a> ListReply<'a> {
    /// A reply over `out`. `E_TOO_BIG` when it cannot hold the header.
    pub fn new(out: &'a mut [u8]) -> Result<ListReply<'a>, Status> {
        if out.len() < REPLY_HEADER {
            return Err(E_TOO_BIG);
        }
        Ok(ListReply {
            out,
            len: REPLY_HEADER,
            n: 0,
        })
    }

    /// Appends `item`; `false` (nothing written) when it does not fit.
    pub fn push(&mut self, item: &ListItem<'_>) -> bool {
        let body = item.body.len().next_multiple_of(4);
        let end = self.len + ITEM_HEADER + body;
        if item.body.len() > u16::MAX as usize || end > self.out.len() {
            return false;
        }
        let at = &mut self.out[self.len..end];
        at.fill(0);
        at[0..4].copy_from_slice(&item.key.to_be_bytes());
        at[4..6].copy_from_slice(&item.kind.to_be_bytes());
        at[6..8].copy_from_slice(&(item.body.len() as u16).to_be_bytes());
        at[8] = item.consumer;
        at[ITEM_HEADER..ITEM_HEADER + item.body.len()].copy_from_slice(item.body);
        self.len = end;
        self.n += 1;
        true
    }

    /// Writes the page for `req` from `items` (in the service's stable order): the items of the requested kind after the first `req.cursor` matches, as many as fit. Returns the reply
    /// length. The next cursor is [`CURSOR_END`] when the items ran out. `E_TOO_BIG` when not even one item fits and one is left.
    pub fn fill<'i>(
        mut self,
        req: &ListRequest,
        items: impl Iterator<Item = ListItem<'i>>,
    ) -> Result<usize, Status> {
        let mut seen = 0u32;
        let mut next = CURSOR_END;
        for item in items.filter(|i| req.kind == ANY_KIND || i.kind == req.kind) {
            seen += 1;
            if seen <= req.cursor as u32 {
                continue;
            }
            if !self.push(&item) {
                if self.n == 0 {
                    return Err(E_TOO_BIG);
                }
                next = (seen - 1).min(CURSOR_END as u32 - 1) as u16;
                break;
            }
        }
        Ok(self.finish(next))
    }

    /// Writes the header (`next` cursor and the count) and returns the reply length.
    pub fn finish(self, next: u16) -> usize {
        self.out[0..2].copy_from_slice(&next.to_be_bytes());
        self.out[2..4].copy_from_slice(&self.n.to_be_bytes());
        self.len
    }
}

/// The reply of `Q_LIST`, read: its next cursor and its items.
pub struct ListItems<'a> {
    rest: &'a [u8],
    left: u16,
    next: u16,
}

impl<'a> ListItems<'a> {
    /// The reply bytes. `E_CONTRACT` for a header that is not there.
    pub fn parse(reply: &'a [u8]) -> Result<ListItems<'a>, Status> {
        let h = reply.get(..REPLY_HEADER).ok_or(E_CONTRACT)?;
        Ok(ListItems {
            rest: &reply[REPLY_HEADER..],
            next: u16::from_be_bytes([h[0], h[1]]),
            left: u16::from_be_bytes([h[2], h[3]]),
        })
    }

    /// The cursor of the next page, or [`CURSOR_END`].
    pub fn next_cursor(&self) -> u16 {
        self.next
    }
}

impl<'a> Iterator for ListItems<'a> {
    type Item = ListItem<'a>;

    fn next(&mut self) -> Option<ListItem<'a>> {
        if self.left == 0 {
            return None;
        }
        let h = self.rest.get(..ITEM_HEADER)?;
        let n = u16::from_be_bytes([h[6], h[7]]) as usize;
        let end = ITEM_HEADER + n.next_multiple_of(4);
        let body = self.rest.get(ITEM_HEADER..ITEM_HEADER + n)?;
        let item = ListItem {
            key: u32::from_be_bytes([h[0], h[1], h[2], h[3]]),
            kind: u16::from_be_bytes([h[4], h[5]]),
            consumer: h[8],
            body,
        };
        self.rest = self.rest.get(end..).unwrap_or(&[]);
        self.left -= 1;
        Some(item)
    }
}

#[cfg(test)]
mod tests;
