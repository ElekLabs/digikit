//! The outcome of one settings request and the completion kept for a ticket, so a retried ticket gets its first reply back.

use super::kind::TEXT_MAX;
use super::request::Request;
use dkrt_sdk::OK;

pub(super) const RETAINED: usize = 4;

#[derive(Clone, Copy)]
pub(super) struct Outcome {
    pub(super) result: i32,
    pub(super) revision: u32,
    pub(super) present: bool,
    pub(super) len: u8,
    pub(super) value: [u8; TEXT_MAX],
}

impl Outcome {
    pub(super) const EMPTY: Self = Self {
        result: OK,
        revision: 0,
        present: false,
        len: 0,
        value: [0; TEXT_MAX],
    };

    pub(super) fn encode(&self, out: &mut [u8]) -> usize {
        out[0] = 0;
        out[1..5].copy_from_slice(&self.result.to_be_bytes());
        out[5..9].copy_from_slice(&self.revision.to_be_bytes());
        out[9] = self.present as u8;
        let len = self.len as usize;
        out[10..10 + len].copy_from_slice(&self.value[..len]);
        10 + len
    }
}

#[derive(Clone, Copy)]
pub(super) struct Completion {
    pub(super) request: Request,
    pub(super) outcome: Outcome,
}

impl Completion {
    pub(super) const EMPTY: Self = Self {
        request: Request::NONE,
        outcome: Outcome::EMPTY,
    };
}
