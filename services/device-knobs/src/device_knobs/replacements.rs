//! The counts of replaced sounds as the owner gives them out: the number of a track of the live kit, and the `State` part, by which a reload of the service keeps
//! every number. A new start of the service starts the modules that use it new too: they are its consumers.
use super::DeviceKnobs;
use crate::host::Host;
use crate::sound_replacements::EXPORT_MAX;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::Track;
use dkrt_abi::provider::{State, Status};
use dkrt_sdk::proto::E_SET_NO_PROJECT;

/// The layout of the exported counts.
const VERSION: u16 = 1;

impl<H: Host> DeviceKnobs<H> {
    pub fn sound_replacements<C: CoreApi>(&self, _: &C, track: Track) -> Result<u32, Status> {
        let record = self.host.live_record();
        if record == 0 {
            return Err(E_SET_NO_PROJECT);
        }
        let kit = self.host.kit_place(record);
        Ok(self.host.replacements(|r| r.count(kit, track.0)))
    }
}

impl<C: CoreApi, H: Host> State<C> for DeviceKnobs<H> {
    const VERSION: u16 = VERSION;
    const ACCEPTS_FROM: u16 = VERSION;

    fn export_max(&self, _: &C) -> usize {
        EXPORT_MAX
    }

    fn export(&mut self, _: &C, out: &mut [u8]) -> usize {
        self.host.replacements(|r| r.export(out))
    }

    fn import(&mut self, _: &C, from: Option<&[u8]>) -> Result<(), Status> {
        if let Some(bytes) = from {
            self.host.replacements(|r| r.import(bytes));
        }
        Ok(())
    }
}
