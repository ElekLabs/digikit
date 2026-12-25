//! The machines service as the host tests of the core's cleanup and invariants see it: its voice rows are its owner's (`Voices`), not the loader's state. A host test
//! reads and seeds them here (the core names no service crate outside `handlers`). Take the test lock first (`test_lock::LOCK`): the file's owner is a static.
use core::ops::{Deref, DerefMut};
use dkrt_svc_machines::voices::voice_rows::RowsImage;
use dkrt_svc_machines_dks::DK_SVC_OWNER;

/// A copy of the voice rows of the file's owner; a change of it goes back when the copy is dropped.
pub(crate) struct Rows(RowsImage);

impl Deref for Rows {
    type Target = RowsImage;
    fn deref(&self) -> &RowsImage {
        &self.0
    }
}

impl DerefMut for Rows {
    fn deref_mut(&mut self) -> &mut RowsImage {
        &mut self.0
    }
}

impl Drop for Rows {
    fn drop(&mut self) {
        let image = self.0;
        DK_SVC_OWNER.with(|m| m.voices_mut().rows_mut().load(image));
    }
}

/// The voice rows of the machines file's owner (started when no one is).
pub(crate) fn vrows() -> Rows {
    crate::package::handlers::dks_decls::machines_start();
    Rows(
        DK_SVC_OWNER
            .with(|m| m.voices().rows().image())
            .expect("the machines owner is idle"),
    )
}

/// Every voice row free again, when the file has an owner (a new one starts so).
pub(crate) fn reset_rows() {
    if !DK_SVC_OWNER.instance().is_null() {
        DK_SVC_OWNER.with(|m| {
            *m.voices_mut() = dkrt_svc_machines::voices::Voices::new();
        });
    }
    dkrt_svc_machines::published::reset();
    dkrt_svc_machines::voices::voice_faults::reset();
    dkrt_svc_machines::controls::key_capture::reset();
}

/// The builder call `dk_machine_add` of the module whose context is `ctx` (its `init` is open), for the machine of `index` of its header table.
pub(crate) unsafe fn add_machine(ctx: *mut u8, index: u32) {
    crate::package::handlers::dks_decls::machines_add_machine(ctx, index);
}
