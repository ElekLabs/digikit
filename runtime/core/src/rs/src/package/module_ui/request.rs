//! One settings request of the Workbench protocol: its verb numbers and the bounded record of a submitted request.

use super::kind::TEXT_MAX;
use dkrt_sdk::proto::E_MSG;

pub(super) const DESCRIBE: u8 = 0;
pub(super) const GET: u8 = 1;
pub(super) const PUT: u8 = 2;
pub(super) const RESET: u8 = 3;
pub(super) const POLL: u8 = 4;
pub(super) const CALL: u8 = 5;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Request {
    pub(super) ticket: u32,
    pub(super) verb: u8,
    pub(super) index: u8,
    pub(super) revision: u32,
    pub(super) len: u8,
    pub(super) value: [u8; TEXT_MAX],
}

impl Request {
    pub(super) const NONE: Self = Self {
        ticket: 0,
        verb: 0,
        index: 0,
        revision: 0,
        len: 0,
        value: [0; TEXT_MAX],
    };

    pub(super) fn value(&self) -> &[u8] {
        &self.value[..self.len as usize]
    }
}

pub(super) fn take_word(input: &mut &[u8]) -> Result<u32, i32> {
    let (word, rest) = input.split_first_chunk::<4>().ok_or(E_MSG)?;
    *input = rest;
    Ok(u32::from_be_bytes(*word))
}
