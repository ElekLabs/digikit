//! `Host`: what the service file gives the owner besides the environment.
use crate::env::Env;
use crate::project_work::{HookRecord, StoreJob};
use dkrt_abi::provider::Status;
use dkrt_abi::service::SettingsOverlay;

/// What the owner needs from the service file besides its parts: the environment (`Env`, in the UI task), the handles it opens at the start and the table of the
/// settings overlay. The write job's file client is not here: the I/O task reads it from the file's own statics.
///
/// # Safety
/// All-zero bytes are the initial state of the implementing type: the owner is made in place from zero bytes (`Provider::start_in`; no copy of the state through the stack).
/// `open` runs on that zeroed value.
pub unsafe trait Host: Env {
    /// The first step of the file's `init`: open the handles (the listing client, core/ui when the image has it). An error is the status of `init`; a failed `open` leaves
    /// nothing that needs a drop.
    fn open(&mut self) -> Result<(), Status>;

    /// A UI pass begins (the clock when the image has no block counter).
    fn begin_pass(&mut self);

    /// The hooks' record of the file (a static: the hooks write it from other tasks). The state a reload carries includes it.
    fn hook_record(&self) -> &'static HookRecord;

    /// The write job's cell of the file (a static: the I/O task works on it). The service may not be taken down while it holds a job.
    fn job(&self) -> &'static StoreJob;

    /// The table that the runtime's settings overlay forwards to (`dkc_settings_overlay_set`).
    fn overlay() -> *const SettingsOverlay;

    /// The state bits as of the end of a pass (`ProjectService::status`): the file publishes a copy that `dk_project_status` reads from any task. A host without exports has nothing to do.
    fn publish(&mut self, _status: u32) {}
}
