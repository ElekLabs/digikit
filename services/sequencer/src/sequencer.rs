//! `Sequencer`: the owner of the service and the lifecycle root of its task side. It checks the caller and the track, then asks `TrackSkips` (skipping whole tracks) or `TrackShaping` (the trigs of an owned track).
//!
//! A module opens the service (`open`: its row) and asks for tracks to be skipped through `skip_tracks`. Neither the interrupt nor the pass clock enters the owner: both work on the `TrigState` the file holds.
//!
//! `track_length` answers how long a track's pass is, read from the firmware (a verb over `TrackLength`).
//!
//! Trig shaping is `shape_claim`, `shape_mask`, `shape_release`, `on_pass`. The pass clock runs in `Ticker::pre_tick`, before the owner is entered, so a module's pass callback may call these verbs; `pre_tick` has no
//! owner, so it reaches the state as every verb does, through `P` (`TrigStateHome`).
//!
//! Lifecycle: `start_in` refuses (`E_REG_DEVICE`) a core whose device is not `DEVICE`. `start_in` and `stop` leave nothing silenced, owned or masked, `detach` of a module releases that module's claim, its tracks (their masks are cleared) and its pass callback. The claims are not carried across a reload of the service: the core takes the
//! consumers down first (their `detach` runs before the state is exported) and they re-run `init`, which opens the service again. A reload while the transport plays is refused by the core for
//! every service (`E_RELOAD_PLAYING`), so the service has no `can_stop`. The C calls are glue over these verbs (`dks/src/exports.rs`).
use crate::firmware::current_steps::CurrentSteps;
use crate::firmware::live_recording::LiveRecording;
use crate::firmware::pass_counters::PassCounters;
use crate::firmware::selected_pattern::SelectedPattern;
use crate::firmware::transport::Transport;
use crate::firmware::view_page::ViewPage;
use crate::pattern::fields::PatternFields;
use crate::pattern::playhead::Playhead;
use crate::pattern::track_length::TrackLength;
use crate::shaping::shape_log::ShapeLog;
use crate::shaping::step_mask::MASK_BYTES;
use crate::shaping::track_owners::TRACKS;
use crate::shaping::track_shaping::TrackShaping;
use crate::skipping::track_skips::TrackSkips;
use crate::trig_state::TrigStateHome;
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

/// `P` is what the file gives the owner: where the firmware's pass counters are read (`PassCounters`) and where the `TrigState` is (`TrigStateHome`); port values and the file's instance, fakes in the tests. `DEVICE` is the runtime id of the device the file is built for: its profile gives the voice tracks a claim may name, as `dk_device_track_count` reports.
pub struct Sequencer<P: PassCounters + TrigStateHome, const DEVICE: u32> {
    skips: TrackSkips,
    _passes: PhantomData<P>,
}

impl<P: PassCounters + TrigStateHome, const DEVICE: u32> Sequencer<P, DEVICE> {
    /// The voice tracks of the device: a claim names a track below this.
    const TRACKS: u32 = voice_tracks(DEVICE);

    /// An owner with no claims.
    const fn new() -> Sequencer<P, DEVICE> {
        Sequencer {
            skips: TrackSkips::new(),
            _passes: PhantomData,
        }
    }

    /// Give `consumer` (a module record + 1) its row. Idempotent: a consumer that has one keeps it, even when the table is full. `E_DECL_FULL` when too many modules hold one.
    pub fn open(&mut self, consumer: u8) -> Result<(), Status> {
        self.skips.open(consumer)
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
        self.skips
            .skip(P::trig_state().silence(), core, consumer, mask)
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
        Self::shaping()
            .claim(core, consumer, tracks as u16)
            .map_err(|conflict| {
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
        if Self::shaping().owner(core, track) != consumer || consumer == 0 {
            return Err(E_CLAIMED);
        }
        // The list count is read here, in task context, and kept beside the mask: the interrupt reads no pattern. A port without the fields, no live pattern or an unusable count publishes the mask
        // with no list, as before. A list that changes while the mask is in force is seen at the next publish (a module publishes each pass).
        let list = TrackLength::<F>::list(track).ok().flatten().unwrap_or(0);
        Self::shaping().mask(core, track, pass, mask, list);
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
        Self::shaping().release(core, consumer, track);
        Ok(())
    }

    /// The module that owns `track` (a record + 1), 0 for none. `E_RANGE` for a track the device lacks.
    pub fn track_owner<C: CoreApi>(&self, core: &C, track: u32) -> Result<u8, Status> {
        self.check_track(track)?;
        Ok(Self::shaping().owner(core, track))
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

    /// Whether the firmware records live now (`LiveRecording`).
    pub fn live_recording<L: LiveRecording>(&self) -> Result<bool, Status> {
        L::on()
    }

    /// The selected pattern, 0 (A01) to 127 (`SelectedPattern`).
    pub fn selected_pattern<P: SelectedPattern>(&self) -> Result<u32, Status> {
        P::index()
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
        Self::shaping().on_pass(core, consumer, call)
    }

    fn check_track(&self, track: u32) -> Result<(), Status> {
        if track < Self::TRACKS {
            Ok(())
        } else {
            Err(E_RANGE)
        }
    }

    /// Trig shaping over the file's state.
    fn shaping() -> TrackShaping<'static> {
        let state = P::trig_state();
        TrackShaping::new(state.owners(), state.masks(), state.clock())
    }
}

impl<C: CoreApi, P: PassCounters + TrigStateHome, const DEVICE: u32> Provider<C>
    for Sequencer<P, DEVICE>
{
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
        self.skips
            .release(P::trig_state().silence(), core, consumer.get());
        Self::shaping().release_module(core, consumer.get());
    }

    fn stop(&mut self, core: &C) {
        self.reset(core);
    }
}

impl<P: PassCounters + TrigStateHome, const DEVICE: u32> Sequencer<P, DEVICE> {
    /// Nothing claimed, silenced, owned, masked or watched.
    fn reset<C: CoreApi>(&mut self, core: &C) {
        self.skips.clear(P::trig_state().silence(), core);
        Self::shaping().clear(core);
    }
}

impl<C: CoreApi, P: PassCounters + TrigStateHome, const DEVICE: u32> Ticker<C>
    for Sequencer<P, DEVICE>
{
    fn tick(&mut self, _core: &C, _phase: u32) {}

    /// The pass callbacks run here, outside the owner, so a module's call into the service is not refused as nested.
    fn pre_tick(core: &C, phase: u32) {
        if phase == tick_phase::EARLY {
            Self::shaping().poll::<C, P>(core);
        }
    }
}

mod trigs;

#[cfg(test)]
mod tests;
