//! `shortcuts` service, the `Query` part: `Q_LIST` lists every binding with the module that registered it (docs/plans/extensibility.md, section 7).
//!
//! An item is one binding, in the order of the table: its key is the hold key and the first press key (`hold << 8 | first`), its kind `LIST_KIND_BINDING`, its consumer the module record + 1 that
//! registered it. The body is the binding's action id hash (4 bytes, big-endian), its label (24) and four bytes: disabled (another owner keeps keys that clash), inactive (a key has no panel
//! code on this device), the press count, then the page flags: bit 0 the binding is for a page (`FLAG_PAGE`), bit 1 it takes keys of an enabled global binding and wins them while its page is on top (`FLAG_SHADOWS`).
use crate::bindings::{LABEL_BYTES, MAX_BINDINGS};
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::query_list::{ListItem, ListReply, ListRequest, Q_LIST};
use dkrt_abi::provider::{Query, Status};
use dkrt_sdk::E_NOT_FOUND;

/// The kind of the items `Q_LIST` gives: a binding.
pub const LIST_KIND_BINDING: u16 = 1;

/// The page flags of the last body byte.
pub const FLAG_PAGE: u8 = 1;
pub const FLAG_SHADOWS: u8 = 2;

/// Bytes of the body of one listed binding.
pub const BODY_BYTES: usize = 4 + LABEL_BYTES + 4;

impl<C: CoreApi, R: KeyRoutine> Query<C> for Shortcuts<R> {
    fn query(&self, _core: &C, op: u32, req: &[u8], reply: &mut [u8]) -> Result<usize, Status> {
        if op != Q_LIST {
            return Err(E_NOT_FOUND);
        }
        let req = ListRequest::parse(req)?;
        // the bindings in table order, compacted: the keys and owner of each, and its body
        let mut head = [(0u32, 0u8); MAX_BINDINGS];
        let mut bodies = [[0u8; BODY_BYTES]; MAX_BINDINGS];
        let mut n = 0;
        for (i, b) in (0..MAX_BINDINGS).filter_map(|i| self.bindings().get(i).map(|b| (i, b))) {
            head[n] = (
                u32::from(b.keys.hold()) << 8 | u32::from(b.keys.press().first()),
                b.owner,
            );
            let body = &mut bodies[n];
            body[..4].copy_from_slice(&b.action.to_be_bytes());
            body[4..4 + LABEL_BYTES].copy_from_slice(&b.label);
            body[4 + LABEL_BYTES] = b.disabled as u8;
            body[4 + LABEL_BYTES + 1] = b.inactive as u8;
            body[4 + LABEL_BYTES + 2] = b.keys.press().count();
            body[4 + LABEL_BYTES + 3] = if b.scope == 0 { 0 } else { FLAG_PAGE }
                | if self.bindings().shadows_global(i) {
                    FLAG_SHADOWS
                } else {
                    0
                };
            n += 1;
        }
        let items = head[..n]
            .iter()
            .zip(&bodies)
            .map(|(&(key, consumer), body)| ListItem {
                key,
                kind: LIST_KIND_BINDING,
                consumer,
                body,
            });
        ListReply::new(reply)?.fill(&req, items)
    }
}
