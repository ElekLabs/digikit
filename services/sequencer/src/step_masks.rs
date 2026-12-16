//! `StepMasks`: the step masks modules publish, in a `Shared` static the interrupt reads (docs/plans/sequencer-change.md sections 1 and 5).
//!
//! A mask is one bit per step of a track (128 at most, 16 bytes). A module publishes the mask of the pass after the one that runs, tagged with that pass number (`publish`, a task). The
//! interrupt asks `admits(track, step, pass)` for each trig with the track's pass counter: when the pass of the published mask has come, the mask takes its place, and the step's
//! bit decides. There is no rule to decode in the interrupt: one masked section, one bit test. A mask for a pass that began before it was published is late: it is dropped, the mask
//! in force stays, and `late_counts` counts it for the track. Passes compare in 28 bits (`PassNumber`). A track with no mask in force admits every step. State is the private `Table`.
use crate::pass_number::PassNumber;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::shared::Shared;

/// Bytes of one mask.
pub const MASK_BYTES: usize = 16;
/// Steps a mask covers; a step at or above it is always admitted.
pub const STEPS: u32 = (MASK_BYTES * 8) as u32;
/// The tracks the table covers (the width of the owners' claim).
const TRACKS: usize = crate::track_owners::TRACKS;

#[derive(Clone, Copy)]
struct Mask {
    held: bool,
    /// The pass number the mask is for (the pending mask) or came in force at (the mask in force).
    pass: u32,
    bits: [u8; MASK_BYTES],
    /// The step-list count of the track when the mask was published (1 to 128), 0 for a track with no list. The builder's step runs to the track length, not the list count, so the bit index is
    /// `step % list`, the position in the pass, as the firmware's builder reduces it. When the count does not divide the length, the position restarts where the step wraps, as it does in the firmware.
    list: u8,
}

const NONE: Mask = Mask {
    held: false,
    pass: 0,
    bits: [0; MASK_BYTES],
    list: 0,
};

struct Table {
    in_force: [Mask; TRACKS],
    pending: [Mask; TRACKS],
    /// Masks that arrived after their pass began, for each track.
    late: [u32; TRACKS],
}

impl Table {
    const fn new() -> Table {
        Table {
            in_force: [NONE; TRACKS],
            pending: [NONE; TRACKS],
            late: [0; TRACKS],
        }
    }

    fn publish(&mut self, track: usize, pass: u32, bits: [u8; MASK_BYTES], list: u8) {
        let pass = PassNumber::of(pass);
        if track < TRACKS {
            // A module publishes the mask of pass N + 1 as soon as it hears pass N begin, which can be before the interrupt has built the first trig of N (and so before `admits` took
            // the mask tagged N out of `pending`). A pending mask of an earlier pass is that mask of N: it comes in force now, so the new one does not replace it.
            let waiting = self.pending[track];
            if waiting.held && PassNumber::behind(waiting.pass, pass) {
                self.in_force[track] = waiting;
            }
        }
        if let Some(slot) = self.pending.get_mut(track) {
            *slot = Mask {
                held: true,
                pass,
                bits,
                list,
            };
        }
    }

    fn admits(&mut self, track: usize, step: u32, pass: u32) -> bool {
        if track >= TRACKS {
            return true;
        }
        let pass = PassNumber::of(pass);
        let next = self.pending[track];
        if next.held && next.pass == pass {
            self.in_force[track] = next;
            self.pending[track].held = false;
        } else if next.held && PassNumber::behind(next.pass, pass) {
            // the pass of the mask began before it arrived: the mask in force stays
            self.pending[track].held = false;
            self.late[track] = self.late[track].wrapping_add(1);
        }
        let mask = &self.in_force[track];
        let step = if mask.list == 0 {
            step
        } else {
            step % u32::from(mask.list)
        };
        !mask.held || step >= STEPS || mask.bits[(step / 8) as usize] >> (step % 8) & 1 != 0
    }

    fn clear(&mut self, track: usize) {
        if track < TRACKS {
            self.in_force[track] = NONE;
            self.pending[track] = NONE;
        }
    }
}

#[no_mangle]
static DKRT_SEQ_MASKS: Shared<Table> = Shared::new(Table::new());

pub struct StepMasks;

impl StepMasks {
    /// `mask` is the step mask of `track` for pass `pass`: it takes its place when the track's pass counter reaches `pass`. Replaces an earlier mask not yet in force. Only the owner of the
    /// track calls it (the service checks `TrackOwners`). `list` is the step-list count of the track at this moment (task context), 0 for none: the mask indexes `step % list` while it is in force.
    pub fn publish<C: CoreApi>(core: &C, track: u32, pass: u32, mask: [u8; MASK_BYTES], list: u8) {
        DKRT_SEQ_MASKS.with(core, |t| t.publish(track as usize, pass, mask, list));
    }

    /// Whether the trig of `track` at `step` plays in pass `pass`: one masked section, no owner, no allocation. The interrupt calls it.
    pub fn admits<C: CoreApi>(core: &C, track: u32, step: u32, pass: u32) -> bool {
        DKRT_SEQ_MASKS.with(core, |t| t.admits(track as usize, step, pass))
    }

    /// `track` has no mask, in force or waiting: all its programmed trigs play.
    pub fn clear<C: CoreApi>(core: &C, track: u32) {
        DKRT_SEQ_MASKS.with(core, |t| t.clear(track as usize));
    }

    /// For each track, the masks that arrived after their pass began, since the service started.
    pub fn late_counts<C: CoreApi>(core: &C) -> [u32; TRACKS] {
        DKRT_SEQ_MASKS.with(core, |t| t.late)
    }

    /// No track has a mask (the service starts or stops).
    pub fn clear_all<C: CoreApi>(core: &C) {
        DKRT_SEQ_MASKS.with(core, |t| *t = Table::new());
    }
}

#[cfg(test)]
mod tests;
