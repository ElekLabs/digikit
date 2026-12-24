//! [`ResidentLink`]: the calls a resident page makes to the shortcuts service, as an effect. The system package implements it over `dkrt_service_query` and `dkrt_service_command` (the provider
//! `shortcuts`); a test gives a fake or the real service behind a driver. Every call is synchronous, on the UI task.

/// The code of a refused or failed call: a negative `E_*` of the SDK (`E_MISSING`: the service is not up; `E_NOT_FOUND`: no such operation or item).
pub type LinkError = i32;

/// The bytes of a module's name in the package's tables.
pub const MODULE_NAME_BYTES: usize = 32;

pub trait ResidentLink {
    /// Query operation `op` of the service: the length of the reply written to `reply`.
    fn query(&mut self, op: u32, request: &[u8], reply: &mut [u8]) -> Result<usize, LinkError>;

    /// Command `op` of the service, with no reply.
    fn command(&mut self, op: u32, request: &[u8]) -> Result<(), LinkError>;

    /// The name of the loaded module record `record` (NUL padded) into `out`; `false` when no module is loaded there.
    fn module_name(&self, record: u8, out: &mut [u8; MODULE_NAME_BYTES]) -> bool;
}
