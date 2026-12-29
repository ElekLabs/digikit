//! What the owner does with a `PoolEvent` (`Reentry`).
use super::Samples;
use crate::events::PoolEvent;
use crate::peak_windows::job_link::JobFile;
use crate::pool_size::{CLIENTS, ENTRIES};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Reentry;

impl<C: CoreApi, F: JobFile> Reentry<C> for Samples<F> {
    type Event = PoolEvent;
    /// One completion for each request that can be in flight (every entry of every client), the loss, and the end of the one peak-window job of each client.
    const QUEUE: usize = CLIENTS * ENTRIES + 1 + CLIENTS;

    fn apply(&mut self, core: &C, event: PoolEvent) {
        match event {
            PoolEvent::Done { req, result } => self.pool_done(req, result),
            PoolEvent::Lost => self.pool_lost(core),
            PoolEvent::PeakDone => self.peak_done(core),
        }
    }
}
