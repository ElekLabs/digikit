//! `lfo` service, the `Query` part: `Q_LIST` lists every shape that a module keeps (docs/plans/extensibility.md, section 7). An item is one shape in wave-number order: its key is the
//! wave number, its kind `KIND_LFO_SHAPE`, its consumer the module record + 1 that keeps it (the platform table's consumer of the row), its body the 4-character name.
use crate::lfo::Lfo;
use crate::shape::{MAX_SHAPES, NAME_LEN, RANGE};
use crate::shape_table::name_of;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::query_list::{ListItem, ListReply, ListRequest, Q_LIST};
use dkrt_abi::provider::{Query, Status};
use dkrt_sdk::records::KIND_LFO_SHAPE;
use dkrt_sdk::E_NOT_FOUND;

impl<C: CoreApi> Query<C> for Lfo {
    fn query(&self, core: &C, op: u32, req: &[u8], reply: &mut [u8]) -> Result<usize, Status> {
        if op != Q_LIST {
            return Err(E_NOT_FOUND);
        }
        let req = ListRequest::parse(req)?;
        let mut names = [[0u8; NAME_LEN]; MAX_SHAPES];
        let mut head = [(0u32, 0u8); MAX_SHAPES];
        let mut n = 0;
        for number in RANGE.lo..=RANGE.hi {
            let consumer = self.waves().consumer(core, number);
            if let (Some(name), true) = (name_of(number), consumer != 0) {
                names[n] = name;
                head[n] = (number, consumer);
                n += 1;
            }
        }
        let items = head[..n]
            .iter()
            .zip(&names)
            .map(|(&(key, consumer), name)| ListItem {
                key,
                kind: KIND_LFO_SHAPE as u16,
                consumer,
                body: name,
            });
        ListReply::new(reply)?.fill(&req, items)
    }
}
