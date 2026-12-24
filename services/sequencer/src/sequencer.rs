//! `Sequencer`: the owner of the service and the lifecycle root of its task side. It holds the `SkipClaims` and is the only writer of `Silence`.
//!
//! A module opens the service (`open`: its row) and asks for tracks to be skipped through `skip_tracks`; the owner records the claim and publishes the union (`Silence::publish`), a masked write the interrupt's
//! `TrigPipeline` reads. The interrupt never enters the owner.
//!
//! `track_length` answers how long a track's pass is, read from the firmware (a verb over `TrackLength`).
//!
//! The same owner runs trig shaping: `shape_claim` (`TrackOwners`), `shape_mask` (`StepMasks`), `shape_release`, `on_pass` (`PassClock`). Each is a verb over its own owner type; the owner checks the track against the
//! device and that the caller owns it. The pass clock runs in `Ticker::pre_tick`, before the owner is entered, so a module's pass callback may call these verbs.
//!
//! Lifecycle: `start_in` refuses (`E_REG_DEVICE`) a core whose device is not `DEVICE`. `start_in` and `stop` leave nothing silenced, owned or masked, `detach` of a module releases that module's claim, its tracks (their masks are cleared) and its pass callback. The claims are not carried across a reload of the service: the core takes the
//! consumers down first (their `detach` runs before the state is exported) and they re-run `init`, which opens the service again. A reload while the transport plays is refused by the core for
//! every service (`E_RELOAD_PLAYING`), so the service has no `can_stop`. The C calls are glue over these verbs (`dks/src/exports.rs`).
use crate::firmware::current_steps::CurrentSteps;
use crate::firmware::pass_counters::PassCounters;
use crate::firmware::transport::Transport;
use crate::firmware::view_page::ViewPage;
use crate::pattern::fields::PatternFields;
use crate::pattern::playhead::Playhead;
use crate::pattern::track_length::TrackLength;
use crate::shaping::pass_clock::PassClock;
use crate::shaping::shape_log::ShapeLog;
use crate::shaping::step_mask::MASK_BYTES;
use crate::shaping::step_masks::StepMasks;
use crate::shaping::track_owners::TrackOwners;
use crate::shaping::track_owners::TRACKS;
use crate::skipping::silence::Silence;
use crate::skipping::skip_claims::SkipClaims;
use core::marker::PhantomData;
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_abi::profiles;
use dkrt_abi::provider::{ConsumerId, Provider, Status, Ticker};
use dkrt_abi::service::tick_phase;
use dkrt_sdk::{E_CLAIMED, E_RANGE, E_REG_DEVICE};

/// The voice tracks of the device with id `device`, from its profile (`[digikit] tracks` of its device file). Evaluated at compile time: a file built for a device with no profile, or with more tracks
/// than the masks are wide, does not compile.
const fn voice_tracks(device: u32) -> u32 {
    let mut i = 0;
    while i < profiles::ALL.len() {
        if profiles::ALL[i].id == device {
            let tracks = profiles::ALL[i].tracks;
            assert!(tracks > 0 && tracks as usize <= TRACKS);
            return tracks;
        }
        i += 1;
    }
    panic!("no profile for this device")
}

/// `P` is where the firmware's pass counters are read (`PassCounters`): the service file's port values, a fake in the tests. `DEVICE` is the runtime id of the device the file is built for: its profile gives the voice tracks a claim may name, as `dk_passes_track_count` reports.
pub struct Sequencer<P: PassCounters, const DEVICE: u32> {
    claims: SkipClaims,
    _passes: PhantomData<P>,
}

impl<P: PassCounters, const DEVICE: u32> Sequencer<P, DEVICE> {
    /// The voice tracks of the device: a claim names a track below this.
    const TRACKS: u32 = voice_tracks(DEVICE);

    /// An owner with no claims.
    const fn new() -> Sequencer<P, DEVICE> {
        Sequencer {
            claims: SkipClaims::new(),
            _passes: PhantomData,
        }
    }

    /// Give `consumer` (a module record + 1) its row. Idempotent: a consumer that has one keeps it, even when the table is full. `E_DECL_FULL` when too many modules hold one.
    pub fn open(&mut self, consumer: u8) -> Result<(), Status> {
        self.claims.open(consumer)
    }

    /// `consumer` skips exactly the tracks of `mask` (bit `t` for track `t`; 0 skips none) from the next builder call on. `E_RANGE` for a bit at or above the device's track count (a track the mask never names always plays), `E_CONTRACT` when
    /// `consumer` has not opened the service.
    pub fn skip_tracks<C: CoreApi>(
        &mut self,
        core: &C,
        consumer: u8,
        mask: u32,
    ) -> Result<(), Status> {
        if mask & !((1 << Self::TRACKS) - 1) != 0 {
            return Err(E_RANGE);
        }
        let mask = u16::try_from(mask).map_err(|_| E_RANGE)?;
        self.claims.set(consumer, mask)?;
        self.publish(core);
        Ok(())
    }

    /// `consumer` owns the tracks of `tracks` (bit `t`: track `t`) for trig shaping. `E_RANGE` for a bit at or above the device's track count, `E_CLAIMED` when another module owns one of them (none is claimed).
    pub fn shape_claim<C: CoreApi>(
        &mut self,
        core: &C,
        consumer: u8,
        tracks: u32,
    ) -> Result<(), Status> {
        if tracks & !((1 << Self::TRACKS) - 1) != 0 {
            return Err(E_RANGE);
        }
        TrackOwners::claim(core, consumer, tracks as u16).map_err(|conflict| {
            ShapeLog::claim_refused(core, consumer, &conflict);
            E_CLAIMED
        })
    }

    /// `consumer` publishes the step `mask` of `track` for pass `pass`; pass 0 is the first pass of every start, kept until replaced or released (`StepMasks::publish`). `E_RANGE` for a track the device lacks, `E_CLAIMED` when `consumer` does not own `track`.
    pub fn shape_mask<C: CoreApi, F: PatternFields>(
        &mut self,
        core: &C,
        consumer: u8,
        track: u32,
        pass: u32,
        mask: [u8; MASK_BYTES],
    ) -> Result<(), Status> {
        self.check_track(track)?;
        if TrackOwners::owner(core, track) != consumer || consumer == 0 {
            return Err(E_CLAIMED);
        }
        // The list count is read here, in task context, and kept beside the mask: the interrupt reads no pattern. A port without the fields, no live pattern or an unusable count publishes the mask
        // with no list, as before. A list that changes while the mask is in force is seen at the next publish (a module publishes each pass).
        let list = TrackLength::<F>::list(track).ok().flatten().unwrap_or(0);
        StepMasks::publish(core, track, pass, mask, list);
        Ok(())
    }

    /// `consumer` gives `track` up when it owns it: its mask goes, all its programmed trigs play. `E_RANGE` for a track the device lacks.
    pub fn shape_release<C: CoreApi>(
        &mut self,
        core: &C,
        consumer: u8,
        track: u32,
    ) -> Result<(), Status> {
        self.check_track(track)?;
        if TrackOwners::release_track(core, consumer, track) {
            self.drop_track(core, track);
        }
        Ok(())
    }

    /// The module that owns `track` (a record + 1), 0 for none. `E_RANGE` for a track the device lacks.
    pub fn track_owner<C: CoreApi>(&self, core: &C, track: u32) -> Result<u8, Status> {
        self.check_track(track)?;
        Ok(TrackOwners::owner(core, track))
    }

    /// The steps `track` plays before it wraps (`TrackLength`), read from the firmware's pattern through `F`. `E_RANGE` for a track the device lacks, `E_NOT_FOUND` when the device's port has no such field, `E_BUSY` when no pattern is
    /// live now (ask again).
    pub fn track_length<F: PatternFields>(&self, track: u32) -> Result<u32, Status> {
        self.check_track(track)?;
        TrackLength::<F>::of(track)
    }

    /// The page of 16 steps the firmware's trig keys show, from 0 (`ViewPage`): one value for all tracks. `E_BUSY` when there is no project yet, `E_NOT_FOUND` when the device's port has no such value.
    pub fn page<V: ViewPage>(&self) -> Result<u32, Status> {
        V::page()
    }

    /// The step `track` plays now, 0 to its length - 1 as the step masks index it (`Playhead`). `E_RANGE` for a track the device lacks, `E_STATE` while the transport is stopped, else the errors of `track_length`.
    pub fn position<F: PatternFields, S: CurrentSteps, X: Transport>(
        &self,
        track: u32,
    ) -> Result<u32, Status> {
        self.check_track(track)?;
        Playhead::<F, S, X>::of(track)
    }

    /// `consumer`'s callback for the passes of its tracks (a module's `init` gives it).
    pub fn on_pass<C: CoreApi>(
        &mut self,
        core: &C,
        consumer: u8,
        call: ModuleCallback,
    ) -> Result<(), Status> {
        PassClock::register(core, consumer, call)
    }

    fn check_track(&self, track: u32) -> Result<(), Status> {
        if track < Self::TRACKS {
            Ok(())
        } else {
            Err(E_RANGE)
        }
    }

    /// A track nobody owns now: no mask, and the clock starts over for its next owner.
    fn drop_track<C: CoreApi>(&self, core: &C, track: u32) {
        StepMasks::clear(core, track);
        PassClock::restart(core, track);
    }

    /// Make the interrupt's mask the union of the claims.
    fn publish<C: CoreApi>(&self, core: &C) {
        Silence::publish(core, self.claims.combined());
    }
}

impl<C: CoreApi, P: PassCounters, const DEVICE: u32> Provider<C> for Sequencer<P, DEVICE> {
    fn start_in(core: &C, slot: &mut MaybeUninit<Sequencer<P, DEVICE>>) -> Result<(), Status> {
        if core.device_id() != DEVICE {
            // a file built for another device, or a device the build does not know: no owner, no guess
            return Err(E_REG_DEVICE);
        }
        slot.write(Sequencer::new()).reset(core);
        Ok(())
    }

    /// A module that unloads (or never finished loading) gives its tracks back: skipped, owned and masked.
    fn detach(&mut self, core: &C, consumer: ConsumerId) {
        self.claims.release(consumer.get());
        self.publish(core);
        PassClock::forget(core, consumer.get());
        let mut freed = TrackOwners::release(core, consumer.get());
        while freed != 0 {
            self.drop_track(core, freed.trailing_zeros());
            freed &= freed - 1;
        }
    }

    fn stop(&mut self, core: &C) {
        self.claims = SkipClaims::new();
        self.reset(core);
    }
}

impl<P: PassCounters, const DEVICE: u32> Sequencer<P, DEVICE> {
    /// Nothing silenced, owned, masked or watched.
    fn reset<C: CoreApi>(&self, core: &C) {
        self.publish(core);
        TrackOwners::clear(core);
        StepMasks::clear_all(core);
        PassClock::clear(core);
    }
}

impl<C: CoreApi, P: PassCounters, const DEVICE: u32> Ticker<C> for Sequencer<P, DEVICE> {
    fn tick(&mut self, _core: &C, _phase: u32) {}

    /// The pass callbacks run here, outside the owner, so a module's call into the service is not refused as nested.
    fn pre_tick(core: &C, phase: u32) {
        if phase == tick_phase::EARLY {
            PassClock::poll::<C, P>(core);
        }
    }
}

mod trigs;

#[cfg(test)]
mod tests;
