//! The `Sampler` as a service: its lifecycle, its `Command` part and its tick. It has no consumers: a computer asks through the
//! command, and a take-down stops a run.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::{Command, Provider, Ticker};
use dkrt_sdk::E_CONTRACT;

use crate::chip::Chip;
use crate::sampler::Sampler;
use crate::wire;

impl<C: CoreApi, H: Chip + Default> Provider<C> for Sampler<H> {
    fn start_in(_core: &C, slot: &mut core::mem::MaybeUninit<Self>) -> Result<(), i32> {
        slot.write(Sampler::new(H::default()));
        Ok(())
    }

    fn stop(&mut self, core: &C) {
        Sampler::stop(self, core);
    }
}

impl<C: CoreApi, H: Chip + Default> Command<C> for Sampler<H> {
    fn command(&mut self, core: &C, op: u32, req: &[u8], reply: &mut [u8]) -> Result<usize, i32> {
        match (op, req) {
            (wire::OP_START, &[a, b]) => {
                self.start(core, u16::from_be_bytes([a, b]))?;
                self.state(reply)
            }
            (wire::OP_STOP, []) => {
                Sampler::stop(self, core);
                self.state(reply)
            }
            (wire::OP_STATE, []) => self.state(reply),
            (wire::OP_READ, &[a, b, c, d, e, f]) => self.read(
                u32::from_be_bytes([a, b, c, d]),
                u16::from_be_bytes([e, f]),
                reply,
            ),
            _ => Err(E_CONTRACT),
        }
    }
}

impl<C: CoreApi, H: Chip + Default> Ticker<C> for Sampler<H> {
    fn tick(&mut self, core: &C, _phase: u32) {
        Sampler::tick(self, core);
    }
}
