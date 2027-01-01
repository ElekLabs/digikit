//! The marks of replaced sounds as the owner gives them out and takes them back, and the `State` part, by which a reload of the service keeps them.
use super::DeviceKnobs;
use crate::host::Host;
use crate::sound_replacements::EXPORT_MAX;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::{State, Status};
use dkrt_sdk::proto::E_SET_NO_PROJECT;

/// The layout of the exported marks.
const VERSION: u16 = 1;

impl<H: Host> DeviceKnobs<H> {
    /// The marked tracks of the kit `kit`, a number of [`Host::live_kit`].
    pub fn replaced<C: CoreApi>(&self, _: &C, kit: u32) -> Result<u32, Status> {
        let stamp = self.project()?;
        Ok(self.host.replacements(|r| r.marked(stamp, kit)))
    }

    /// The reader has seen to the marks of `tracks` of the kit `kit`.
    pub fn take_replaced<C: CoreApi>(&self, _: &C, kit: u32, tracks: u32) -> Result<(), Status> {
        let stamp = self.project()?;
        self.host.replacements(|r| r.take(stamp, kit, tracks));
        Ok(())
    }

    fn project(&self) -> Result<u32, Status> {
        match self.host.project_stamp() {
            0 => Err(E_SET_NO_PROJECT),
            stamp => Ok(stamp),
        }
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
