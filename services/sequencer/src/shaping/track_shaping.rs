//! `TrackShaping`: the shaping of owned tracks: who owns a track, its step masks and the pass clock of its owner. It is the only writer of those three tables (of `TrigState`), which it is given, and has no state of its own.
use crate::firmware::pass_counters::PassCounters;
use crate::shaping::claim_conflict::ClaimConflict;
use crate::shaping::pass_clock::PassClock;
use crate::shaping::step_mask::{StepMask, MASK_BYTES};
use crate::shaping::step_masks::StepMasks;
use crate::shaping::track_owners::TrackOwners;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::provider::Status;

#[derive(Clone, Copy)]
pub(crate) struct TrackShaping<'a> {
    owners: &'a TrackOwners,
    masks: &'a StepMasks,
    clock: &'a PassClock,
}

impl<'a> TrackShaping<'a> {
    #[inline]
    pub(crate) const fn new(
        owners: &'a TrackOwners,
        masks: &'a StepMasks,
        clock: &'a PassClock,
    ) -> TrackShaping<'a> {
        TrackShaping {
            owners,
            masks,
            clock,
        }
    }

    /// `consumer` owns the tracks of `tracks`, all or none (`TrackOwners::claim`).
    #[inline]
    pub(crate) fn claim<C: CoreApi>(
        self,
        core: &C,
        consumer: u8,
        tracks: u16,
    ) -> Result<(), ClaimConflict> {
        self.owners.claim(core, consumer, tracks)
    }

    /// The owner of `track` (a module record + 1), 0 for none.
    #[inline]
    pub(crate) fn owner<C: CoreApi>(self, core: &C, track: u32) -> u8 {
        self.owners.owner(core, track)
    }

    /// The step mask of `track` for pass `pass` (`StepMasks::publish`). The caller has checked that the module owns the track.
    #[inline]
    pub(crate) fn mask<C: CoreApi>(
        self,
        core: &C,
        track: u32,
        pass: u32,
        mask: [u8; MASK_BYTES],
        list: u8,
    ) {
        self.masks.publish(core, track, pass, mask, list);
    }

    /// The mask the trig keys show (`StepMasks::shown`).
    #[inline]
    pub(crate) fn shown<C: CoreApi>(
        self,
        core: &C,
        track: u32,
        pass: u32,
        stopped: bool,
    ) -> Option<StepMask> {
        self.masks.shown(core, track, pass, stopped)
    }

    /// `consumer` gives `track` up when it owns it: its mask goes, all its programmed trigs play.
    #[inline]
    pub(crate) fn release<C: CoreApi>(self, core: &C, consumer: u8, track: u32) {
        if self.owners.release_track(core, consumer, track) {
            self.drop_track(core, track);
        }
    }

    /// `consumer` goes (its module unloads): its pass callback and all its tracks.
    #[inline]
    pub(crate) fn release_module<C: CoreApi>(self, core: &C, consumer: u8) {
        self.clock.forget(core, consumer);
        let mut freed = self.owners.release(core, consumer);
        while freed != 0 {
            self.drop_track(core, freed.trailing_zeros());
            freed &= freed - 1;
        }
    }

    /// `consumer`'s callback for the passes of its tracks.
    #[inline]
    pub(crate) fn on_pass<C: CoreApi>(
        self,
        core: &C,
        consumer: u8,
        call: ModuleCallback,
    ) -> Result<(), Status> {
        self.clock.register(core, consumer, call)
    }

    /// Run the pass callbacks that are due (`PassClock::poll`).
    #[inline]
    pub(crate) fn poll<C: CoreApi, P: PassCounters>(self, core: &C) {
        self.clock.poll::<C, P>(core, self.owners, self.masks);
    }

    /// Nothing owned, masked or watched (the service starts or stops).
    #[inline]
    pub(crate) fn clear<C: CoreApi>(self, core: &C) {
        self.owners.clear(core);
        self.masks.clear_all(core);
        self.clock.clear(core);
    }

    /// A track nobody owns now: no mask, and the clock starts over for its next owner.
    #[inline]
    fn drop_track<C: CoreApi>(self, core: &C, track: u32) {
        self.masks.clear(core, track);
        self.clock.restart(core, track);
    }
}
