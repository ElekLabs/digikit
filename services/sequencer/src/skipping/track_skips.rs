//! `TrackSkips`: who wants which tracks silent, and the combined mask the interrupt reads. It owns the claims and is the only writer of `Silence`.
use crate::skipping::silence::Silence;
use crate::skipping::skip_claims::SkipClaims;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;

pub(crate) struct TrackSkips {
    claims: SkipClaims,
}

impl TrackSkips {
    #[inline]
    pub(crate) const fn new() -> TrackSkips {
        TrackSkips {
            claims: SkipClaims::new(),
        }
    }

    /// Give `consumer` its row (`SkipClaims::open`).
    #[inline]
    pub(crate) fn open(&mut self, consumer: u8) -> Result<(), Status> {
        self.claims.open(consumer)
    }

    /// `consumer` skips exactly the tracks of `mask` from the next builder call on. `E_CONTRACT` when it has no row, and nothing changes.
    #[inline]
    pub(crate) fn skip<C: CoreApi>(
        &mut self,
        silence: &Silence,
        core: &C,
        consumer: u8,
        mask: u16,
    ) -> Result<(), Status> {
        self.claims.set(consumer, mask)?;
        self.publish(silence, core);
        Ok(())
    }

    /// Close `consumer`'s row: its tracks play again (idempotent).
    #[inline]
    pub(crate) fn release<C: CoreApi>(&mut self, silence: &Silence, core: &C, consumer: u8) {
        self.claims.release(consumer);
        self.publish(silence, core);
    }

    /// No claims, no track silent (the service starts or stops).
    #[inline]
    pub(crate) fn clear<C: CoreApi>(&mut self, silence: &Silence, core: &C) {
        self.claims = SkipClaims::new();
        self.publish(silence, core);
    }

    /// Make the interrupt's mask the union of the claims.
    #[inline]
    fn publish<C: CoreApi>(&self, silence: &Silence, core: &C) {
        silence.publish(core, self.claims.combined());
    }
}
