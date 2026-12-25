//! [`ResidentLink`]: the calls a resident page makes to the shortcuts service, as an effect. The system package implements it over `dkrt_service_query` and `dkrt_service_command` (the provider
//! `shortcuts`); a test gives a fake or the real service behind a driver. Every call is synchronous, on the UI task.

use super::{Refused, SaveRefusal, Scope, WrittenStores};
use core::ffi::CStr;
use dkrt_abi::binding::TargetId;

/// The code of a refused or failed call: a negative `E_*` of the SDK (`E_MISSING`: the service is not up; `E_NOT_FOUND`: no such operation or item).
pub type LinkError = i32;

/// The bytes of a module's name in the package's tables.
pub const MODULE_NAME_BYTES: usize = 32;

pub trait ResidentLink {
    /// Query operation `op` of the service: the length of the reply written to `reply`.
    fn query(&mut self, op: u32, request: &[u8], reply: &mut [u8]) -> Result<usize, LinkError>;

    /// Command `op` of the service, with no reply.
    fn command(&mut self, op: u32, request: &[u8]) -> Result<(), LinkError>;

    /// The runtime id of the device (`DeviceProfile::id`): which table of stock combinations holds.
    fn device_id(&self) -> u32;

    /// Asks the user a YES or NO question through the stock confirm, two lines. The answer goes to the page that is open now
    /// ([`PageSlot::answer`](super::PageSlot::answer)). Refused when it cannot be asked: no answer comes.
    fn confirm(&mut self, title: &CStr, text: &CStr) -> Result<(), Refused>;

    /// Whether the device record can keep a change.
    fn can_save(&self) -> bool;

    /// Whether a project service is there.
    fn has_project(&self) -> bool;

    /// The user's bindings (`UserBindings` of the runtime, not the service): give `target` the key source `source` in `scope`.
    fn rebind(
        &mut self,
        target: TargetId,
        scope: Scope,
        source: [u8; 4],
    ) -> Result<WrittenStores, SaveRefusal>;

    /// Give `target` its module's keys again.
    fn reset(&mut self, target: TargetId) -> Result<WrittenStores, SaveRefusal>;

    /// The name of the loaded module record `record` (NUL padded) into `out`; `false` when no module is loaded there.
    fn module_name(&self, record: u8, out: &mut [u8; MODULE_NAME_BYTES]) -> bool;
}
