//! `TrackOwners`: which module owns which track for trig shaping, the one table of trig shaping (docs/plans/sequencer-change.md section 4).
//!
//! A track has at most one owner: a second claim on an owned track is refused (`ClaimConflict`, which the service reports as `E_CLAIMED`) and changes nothing. The table is a `Shared` of `TrigState`: the pass clock reads it in the UI pass, before the service's owner is entered, so it cannot be a field of the owner. The state is the private `Table`; each verb is one masked section,
//! and `TrackShaping` is the only writer.
use crate::shaping::claim_conflict::ClaimConflict;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::shared::Shared;

/// The tracks the table covers: the width of the claim mask.
pub const TRACKS: usize = u16::BITS as usize;

/// One owner (a module record + 1, 0 for none) per track.
struct Table {
    owner: [u8; TRACKS],
}

impl Table {
    const fn new() -> Table {
        Table { owner: [0; TRACKS] }
    }

    fn claim(&mut self, consumer: u8, tracks: u16) -> Result<(), ClaimConflict> {
        let named = (0..TRACKS).filter(|t| tracks >> t & 1 != 0);
        let held = named
            .clone()
            .find(|&t| consumer == 0 || (self.owner[t] != 0 && self.owner[t] != consumer));
        if let Some(t) = held {
            return Err(ClaimConflict::new(t as u32, self.owner[t]));
        }
        for t in named {
            self.owner[t] = consumer;
        }
        Ok(())
    }

    /// The tracks `consumer` held, now free.
    fn release(&mut self, consumer: u8) -> u16 {
        let mut freed = 0;
        for t in 0..TRACKS {
            if consumer != 0 && self.owner[t] == consumer {
                self.owner[t] = 0;
                freed |= 1 << t;
            }
        }
        freed
    }
}

pub(crate) struct TrackOwners(Shared<Table>);

impl TrackOwners {
    pub(crate) const fn new() -> TrackOwners {
        TrackOwners(Shared::new(Table::new()))
    }

    /// `consumer` owns the tracks of `tracks` (bit `t`: track `t`), all or none: `ClaimConflict` (the lowest track and its owner) when another module owns one of them. A track it owns already stays its own.
    pub(super) fn claim<C: CoreApi>(
        &self,
        core: &C,
        consumer: u8,
        tracks: u16,
    ) -> Result<(), ClaimConflict> {
        self.0.with(core, |t| t.claim(consumer, tracks))
    }

    /// `consumer` gives up every track it owns; the tracks it held (idempotent: 0 when it held none).
    pub(super) fn release<C: CoreApi>(&self, core: &C, consumer: u8) -> u16 {
        self.0.with(core, |t| t.release(consumer))
    }

    /// `consumer` gives up `track` when it owns it; whether it did.
    pub(super) fn release_track<C: CoreApi>(&self, core: &C, consumer: u8, track: u32) -> bool {
        self.0.with(core, |t| {
            let owned = t.owner.get(track as usize) == Some(&consumer) && consumer != 0;
            if owned {
                t.owner[track as usize] = 0;
            }
            owned
        })
    }

    /// The owner of `track` (a module record + 1), 0 for none and for a track outside the table.
    pub(super) fn owner<C: CoreApi>(&self, core: &C, track: u32) -> u8 {
        self.0
            .with(core, |t| t.owner.get(track as usize).copied().unwrap_or(0))
    }

    /// Every track's owner in one masked section.
    pub(super) fn owners<C: CoreApi>(&self, core: &C) -> [u8; TRACKS] {
        self.0.with(core, |t| t.owner)
    }

    /// No track is owned (the service starts or stops).
    pub(super) fn clear<C: CoreApi>(&self, core: &C) {
        self.0.with(core, |t| *t = Table::new());
    }
}

#[cfg(test)]
mod tests;
