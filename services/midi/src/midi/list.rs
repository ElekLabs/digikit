//! The list of the mappings as a caller gets it (`dk_midi_list`): one row for each used slot, with its state now.
use super::{Host, Midi};
use crate::mappings::{Mapping, ANY_MACHINE, SLOTS};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;

/// `Row::state`: a message of the source sets the knob now; the knob is not there now; this version cannot use the record.
pub const WORKS: u8 = 1;
pub const ABSENT: u8 = 2;
pub const UNKNOWN: u8 = 3;

/// One used slot as `list` gives it (`dk_midi_row`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Row {
    pub mapping: Mapping,
    pub slot: u8,
    pub state: u8,
    pub reserved: u16,
}

const _: () = assert!(core::mem::size_of::<Row>() == 20);

impl<H: Host> Midi<H> {
    /// The used slots from slot `first` on, at most `out.len()`; the count written.
    pub fn list<C: CoreApi>(
        &mut self,
        core: &C,
        first: u32,
        out: &mut [Row],
    ) -> Result<u32, Status> {
        let (limits, mappings) = (self.open(core)?, self.host.mappings());
        let mut count = 0;
        let mut next = first.min(SLOTS as u32) as usize;
        while next < SLOTS {
            let slot = next;
            next += 1;
            let mapping = *mappings.record(slot);
            if mapping.is_empty() {
                continue;
            }
            let Some(to) = out.get_mut(count) else {
                break;
            };
            let live = mappings.live(slot);
            let machine = live as u8 & ANY_MACHINE;
            let state = if !mapping.valid(limits) {
                UNKNOWN
            } else if live != 0
                && (machine == ANY_MACHINE
                    || core.track_type(mapping.track()) == i32::from(machine))
            {
                WORKS
            } else {
                ABSENT
            };
            *to = Row {
                mapping,
                slot: slot as u8,
                state,
                reserved: 0,
            };
            count += 1;
        }
        Ok(count as u32)
    }
}
