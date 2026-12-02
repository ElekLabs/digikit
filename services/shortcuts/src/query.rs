//! `shortcuts` service, the `Query` part: `Q_LIST` lists every binding with the module that registered it (docs/plans/extensibility.md, section 7).
//!
//! An item is one binding, in the order of the table: its key is the two logical keys (`first << 8 | second`), its kind `KIND_SHORTCUT`, its consumer the module record + 1 that
//! registered it. The body is the binding's id (16 bytes, NUL padded), its label (24) and four flag bytes: disabled (another owner keeps the same keys), inactive (a key has no panel
//! code on this device), then two reserved.
use crate::bindings::{ID_BYTES, LABEL_BYTES, MAX_BINDINGS};
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::query_list::{ListItem, ListReply, ListRequest, Q_LIST};
use dkrt_abi::provider::{Query, Status};
use dkrt_sdk::records::KIND_SHORTCUT;
use dkrt_sdk::E_NOT_FOUND;

/// Bytes of the body of one listed binding.
pub const BODY_BYTES: usize = ID_BYTES + LABEL_BYTES + 4;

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
        for b in (0..MAX_BINDINGS).filter_map(|i| self.table().get(i)) {
            head[n] = (u32::from(b.keys[0]) << 8 | u32::from(b.keys[1]), b.owner);
            let body = &mut bodies[n];
            body[..ID_BYTES].copy_from_slice(&b.id);
            body[ID_BYTES..ID_BYTES + LABEL_BYTES].copy_from_slice(&b.label);
            body[ID_BYTES + LABEL_BYTES] = b.disabled as u8;
            body[ID_BYTES + LABEL_BYTES + 1] = b.inactive as u8;
            n += 1;
        }
        let items = head[..n]
            .iter()
            .zip(&bodies)
            .map(|(&(key, consumer), body)| ListItem {
                key,
                kind: KIND_SHORTCUT as u16,
                consumer,
                body,
            });
        ListReply::new(reply)?.fill(&req, items)
    }
}
