//! `Sequencer`: the owner of the service and the lifecycle root of its task side. It holds the `SkipClaims` and is the only writer of `Silence`.
//!
//! A module opens the service (`open`: its row) and asks for tracks to be skipped through `skip_tracks`; the owner records the claim and publishes the union (`Silence::publish`), a masked write the interrupt's
//! `TrigPipeline` reads. The interrupt never enters the owner.
//!
//! Lifecycle: `start_in` and `stop` leave nothing silenced, `detach` of a module releases that module's claim. The claims are not carried across a reload of the service: the core takes the
//! consumers down first (their `detach` runs before the state is exported) and they re-run `init`, which opens the service again. A reload while the transport plays is refused by the core for
//! every service (`E_RELOAD_PLAYING`), so the service has no `can_stop`. The C calls are glue over these verbs (`dks/src/builder.rs`).
use crate::silence::Silence;
use crate::skip_claims::SkipClaims;
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::provider::{ConsumerId, Provider, Status};
use dkrt_sdk::E_RANGE;

pub struct Sequencer {
    claims: SkipClaims,
    /// The voice tracks of the running device (`[digikit] tracks` of its profile, as `dk_device_track_count` reports): the tracks a claim may name. 0 for a device without a profile.
    tracks: u32,
}

impl Sequencer {
    /// An owner for a device with `tracks` voice tracks, no claims.
    pub const fn new(tracks: u32) -> Sequencer {
        Sequencer {
            claims: SkipClaims::new(),
            tracks,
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
        if mask & !((1 << self.tracks) - 1) != 0 {
            return Err(E_RANGE);
        }
        let mask = u16::try_from(mask).map_err(|_| E_RANGE)?;
        self.claims.set(consumer, mask)?;
        self.publish(core);
        Ok(())
    }

    /// Make the interrupt's mask the union of the claims.
    fn publish<C: CoreApi>(&self, core: &C) {
        Silence::publish(core, self.claims.combined());
    }
}

impl<C: CoreApi> Provider<C> for Sequencer {
    fn start_in(core: &C, slot: &mut MaybeUninit<Sequencer>) -> Result<(), Status> {
        let tracks = DeviceProfile::by_id(core.device_id()).map_or(0, |p| p.tracks);
        slot.write(Sequencer::new(tracks)).publish(core);
        Ok(())
    }

    /// A module that unloads (or never finished loading) gives its tracks back.
    fn detach(&mut self, core: &C, consumer: ConsumerId) {
        self.claims.release(consumer.get());
        self.publish(core);
    }

    fn stop(&mut self, core: &C) {
        self.claims = SkipClaims::new();
        self.publish(core);
    }
}

#[cfg(test)]
mod tests;
