//! `Sequencer`: the owner of the service and the one place its mute mask lives.
//!
//! The trig builder call hook runs in the per-tick interrupt, which may not enter the owner (the owner's busy state is a task-level rule). The mask therefore sits in a `Shared` static,
//! `DKRT_SEQ_MUTE`, next to the owner: the interrupt reads it in a masked section (`Sequencer::decide`), the owner's verbs change it in one. The name is state a device test reads or
//! pokes by symbol (as `DKRT_FXS` of the fx service).
//!
//! Prototype scaffolding: `Sequencer::decide`, `DKRT_SEQ_MUTE` and the claims are the relay proof's, and will be replaced by the trig callback chain (mute and solo are module policy).
//!
//! Lifecycle: `start_in` and `stop` clear the mask, and `detach` of a module lifts that module's mutes. A reload while the transport plays is refused by the core for every service (`E_RELOAD_PLAYING`), so the service has no `can_stop`.
use crate::mute_claims::MuteClaims;
use crate::track_mute::TrackMute;
use crate::trig_build::TrigBuild;
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::{ConsumerId, Provider, Status};
use dkrt_abi::shared::Shared;
use dkrt_abi::site_frame::Action;
use dkrt_sdk::E_CONTEXT;

#[no_mangle]
pub static DKRT_SEQ_MUTE: Shared<TrackMute> = Shared::new(TrackMute::new());

/// The owner object of the service: the claims of the modules that mute tracks. The mask the interrupt reads is the static above, which `publish` sets to the merge of the claims.
pub struct Sequencer {
    claims: MuteClaims,
}

impl Default for Sequencer {
    fn default() -> Self {
        Self::new()
    }
}

impl Sequencer {
    pub const fn new() -> Sequencer {
        Sequencer {
            claims: MuteClaims::new(),
        }
    }

    /// `holder` (a module record + 1) mutes `track`'s audio trigs from the next builder call on. `E_RANGE` for a track outside the mask, `E_DECL_FULL` when too many modules hold mutes.
    pub fn mute<C: CoreApi>(&mut self, core: &C, holder: u8, track: u32) -> Result<(), Status> {
        self.hold(core, holder, track, true)
    }

    /// `holder` lifts its mute of `track`; the track plays unless another module still mutes it.
    pub fn unmute<C: CoreApi>(&mut self, core: &C, holder: u8, track: u32) -> Result<(), Status> {
        self.hold(core, holder, track, false)
    }

    /// The call `dk_sequencer_track_mute(ctx, track, muted)`: the module whose context is `ctx` mutes (`muted` nonzero) or unmutes `track`. 0, `E_RANGE`, `E_DECL_FULL`, or
    /// `E_CONTEXT` when `ctx` is not the context of the module that runs now.
    ///
    /// # Safety
    /// `ctx` is any pointer: the core only compares it.
    pub unsafe fn track_mute_call<C: CoreApi>(
        &mut self,
        core: &C,
        ctx: *const u8,
        track: u32,
        muted: u32,
    ) -> i32 {
        let holder = core.module_of(ctx);
        if holder == 0 {
            return E_CONTEXT;
        }
        let done = if muted != 0 {
            self.mute(core, holder, track)
        } else {
            self.unmute(core, holder, track)
        };
        done.err().unwrap_or(0)
    }

    pub fn is_muted<C: CoreApi>(&self, core: &C, track: u32) -> bool {
        DKRT_SEQ_MUTE.with(core, |m| m.is_muted(track))
    }

    fn hold<C: CoreApi>(
        &mut self,
        core: &C,
        holder: u8,
        track: u32,
        muted: bool,
    ) -> Result<(), Status> {
        self.claims.set(holder, track, muted)?;
        self.publish(core);
        Ok(())
    }

    /// Make the interrupt's mask the merge of the claims: one masked section, the only write of the static outside `stop`.
    fn publish<C: CoreApi>(&self, core: &C) {
        let merged = self.claims.merged();
        DKRT_SEQ_MUTE.with(core, |m| *m = merged);
    }

    /// The answer for one builder call, from the interrupt: one masked section over the mask, no owner, no allocation. A muted track consumes the call with the builder's "no event" (the stock code drops the trig); any other call runs the stock builder.
    pub fn decide<C: CoreApi>(core: &C, trig: &TrigBuild) -> Action {
        if DKRT_SEQ_MUTE.with(core, |m| m.is_muted(trig.track())) {
            Action::Consumed(TrigBuild::NO_EVENT)
        } else {
            Action::Continue
        }
    }
}

impl<C: CoreApi> Provider<C> for Sequencer {
    fn start_in(core: &C, slot: &mut MaybeUninit<Sequencer>) -> Result<(), Status> {
        slot.write(Sequencer::new()).publish(core);
        Ok(())
    }

    /// A module that unloads (or never finished loading) gives its mutes back.
    fn detach(&mut self, core: &C, consumer: ConsumerId) {
        self.claims.release(consumer.get());
        self.publish(core);
    }

    fn stop(&mut self, core: &C) {
        self.claims = MuteClaims::new();
        self.publish(core);
    }
}

#[cfg(test)]
mod tests;
