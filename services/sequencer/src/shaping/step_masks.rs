//! `StepMasks`: the step masks modules publish, in a `Shared` static the interrupt reads (docs/plans/sequencer-change.md sections 1 and 5).
//!
//! A mask is one bit per step of a track (128 at most, 16 bytes). A module publishes the mask of the pass after the one that runs, tagged with that pass number (`publish`, a task). The
//! interrupt asks `admits(track, step, pass)` for each trig with the track's pass counter: when the pass of the published mask has come, the mask takes its place, and the step's
//! bit decides. There is no rule to decode in the interrupt: one masked section, one bit test. A mask for a pass that began before it was published is late: it is dropped, the mask
//! in force stays, and `late_counts` counts it for the track. Passes compare in 28 bits (`PassNumber`). A track with no mask in force admits every step. State is the private `Table`.
//!
//! A mask left waiting by an earlier run (the transport stopped at counter 5 with a mask for pass 6) stays until the module publishes again. A module that hears a start publishes its masks again, and that replaces it; the table has no rule for it.
//!
//! Pass 0 is the first pass of every start: the firmware zeroes the pass counter at PLAY and at CONTINUE (finding 196 section 16), so a mask published for pass 0 is kept apart (`first`), used at each
//! start and not used up, until it is replaced or the track is released. A track with no `first` mask plays its first pass after each start as programmed (the mask of the last run used to stay in force there). `admits` and `rests` read the same `ruling` mask. A stopped transport shows `first` on the trig keys and in a freeze (`shown`).
use crate::shaping::pass_number::PassNumber;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::shared::Shared;

/// Bytes of one mask.
pub const MASK_BYTES: usize = 16;
/// Steps a mask covers; a step at or above it is always admitted.
pub const STEPS: u32 = (MASK_BYTES * 8) as u32;
/// The tracks the table covers (the width of the owners' claim).
const TRACKS: usize = crate::shaping::track_owners::TRACKS;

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

impl Mask {
    /// Whether `step` plays under this mask: no mask plays everything; otherwise the shared rule of [`crate::shaping::mask_bits::plays`] (the bit index is `step % list` when the mask came with a list count).
    fn plays(&self, step: u32) -> bool {
        !self.held || crate::shaping::mask_bits::plays(&self.bits, self.list, step)
    }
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
    /// The mask of pass 0, for each track: kept until replaced or released, so each start of the transport plays it (the firmware's pass counter starts over at PLAY and CONTINUE).
    first: [Mask; TRACKS],
    /// Masks that arrived after their pass began, for each track.
    late: [u32; TRACKS],
}

impl Table {
    const fn new() -> Table {
        Table {
            in_force: [NONE; TRACKS],
            pending: [NONE; TRACKS],
            first: [NONE; TRACKS],
            late: [0; TRACKS],
        }
    }

    fn publish(&mut self, track: usize, pass: u32, bits: [u8; MASK_BYTES], list: u8) {
        let pass = PassNumber::of(pass);
        if pass == 0 {
            // pass 0 has no pass before it to be published in: this mask is the one of every start, and a mask waiting for pass 1 is not its concern
            if let Some(slot) = self.first.get_mut(track) {
                *slot = Mask {
                    held: true,
                    pass,
                    bits,
                    list,
                };
            }
            return;
        }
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
        if pass == 0 {
            // a start: the mask in force of the run before is not the first pass's, and what plays now stays in force if pass 1 has no mask of its own
            self.in_force[track] = self.first[track];
        }
        let next = self.pending[track];
        if pass != 0 && next.held && next.pass == pass {
            self.in_force[track] = next;
            self.pending[track].held = false;
        } else if pass != 0 && next.held && PassNumber::behind(next.pass, pass) {
            // the pass of the mask began before it arrived: the mask in force stays
            self.pending[track].held = false;
            self.late[track] = self.late[track].wrapping_add(1);
        }
        self.ruling(track, pass).plays(step)
    }

    /// The mask that rules `pass` of `track` without changing anything: the first mask in pass 0; a mask waiting for exactly this pass; else the mask in force. `admits` puts a
    /// waiting mask in force at the pass's first trig, so reading it before that gives the same answer.
    fn ruling(&self, track: usize, pass: u32) -> &Mask {
        let pass = PassNumber::of(pass);
        let next = &self.pending[track];
        if pass == 0 {
            &self.first[track]
        } else if next.held && next.pass == pass {
            next
        } else {
            &self.in_force[track]
        }
    }

    /// The mask a track is shown and frozen by, the one choice of it: with the transport stopped the next start plays the first mask (pass 0); otherwise the mask `admits` would use for `pass`
    /// ([`Table::ruling`]), read without putting a waiting mask in force or counting a late one. `None` for a track outside the table and for a track with no such mask (all its trigs play).
    fn shown(&self, track: usize, pass: u32, stopped: bool) -> Option<&Mask> {
        if track >= TRACKS {
            return None;
        }
        let mask = if stopped {
            &self.first[track]
        } else {
            self.ruling(track, pass)
        };
        mask.held.then_some(mask)
    }

    /// Whether the trig of `step` is rested by the mask [`Table::shown`] gives, and nothing else: nothing comes in force, nothing is counted late.
    fn rests(&self, track: usize, step: u32, pass: u32, stopped: bool) -> bool {
        self.shown(track, pass, stopped)
            .is_some_and(|m| !m.plays(step))
    }

    fn clear(&mut self, track: usize) {
        if track < TRACKS {
            self.in_force[track] = NONE;
            self.pending[track] = NONE;
            self.first[track] = NONE;
        }
    }
}

#[no_mangle]
static DKRT_SEQ_MASKS: Shared<Table> = Shared::new(Table::new());

pub struct StepMasks;

impl StepMasks {
    /// `mask` is the step mask of `track` for pass `pass`: it takes its place when the track's pass counter reaches `pass`. Replaces an earlier mask not yet in force. Pass 0 is the first pass of
    /// every start (the firmware's counter starts over at PLAY and CONTINUE): its mask is kept until replaced or released, and is not used up. Only the owner of the
    /// track calls it (the service checks `TrackOwners`). `list` is the step-list count of the track at this moment (task context), 0 for none: the mask indexes `step % list` while it is in force.
    pub fn publish<C: CoreApi>(core: &C, track: u32, pass: u32, mask: [u8; MASK_BYTES], list: u8) {
        DKRT_SEQ_MASKS.with(core, |t| t.publish(track as usize, pass, mask, list));
    }

    /// Whether the trig of `track` at `step` plays in pass `pass`: one masked section, no owner, no allocation. The interrupt calls it.
    pub fn admits<C: CoreApi>(core: &C, track: u32, step: u32, pass: u32) -> bool {
        DKRT_SEQ_MASKS.with(core, |t| t.admits(track as usize, step, pass))
    }

    /// Whether the trig of `track` at `step` is rested for the LED that shows it: by the mask the next start plays when the transport is `stopped` (the first mask; a track without one plays as programmed, so
    /// nothing is rested), else by the mask `admits` would apply in pass `pass` (the track's pass counter now), read without putting a waiting mask in force and without counting a late one. A task or the UI
    /// reads it (one masked section, no allocation).
    pub fn rests<C: CoreApi>(core: &C, track: u32, step: u32, pass: u32, stopped: bool) -> bool {
        DKRT_SEQ_MASKS.with(core, |t| t.rests(track as usize, step, pass, stopped))
    }

    /// The step mask and the step-list count (0 for none) of the mask [`StepMasks::rests`] goes by, for a freeze to turn into mutes with the same rule. `None` when the track has no such mask.
    pub fn shown<C: CoreApi>(
        core: &C,
        track: u32,
        pass: u32,
        stopped: bool,
    ) -> Option<([u8; MASK_BYTES], u8)> {
        DKRT_SEQ_MASKS.with(core, |t| {
            t.shown(track as usize, pass, stopped)
                .map(|m| (m.bits, m.list))
        })
    }

    /// `track` has no mask, in force, waiting or first: all its programmed trigs play.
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
