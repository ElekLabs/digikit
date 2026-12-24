//! `ProjectService` over a reload of the service file (the `State` part of the owner): what the old copy hands the new one and the rule for when it may.
//!
//! The service may be taken down when nothing is in flight: its stage is idle, no store job is posted and the hooks' work is started (`can_carry`). Then the state is the bound
//! project (live image, binding, the pair the image belongs to, file, dirty flag, generation, epoch), the restore of the module list, the deferred flag and the hooks' record. The hooks' record is
//! outside the engine (the file's static, written by the hooks until they are restored), so the owner passes it in. Unsaved edits stay in RAM: nothing is written to the store.
//! A listing, a task run or an unstarted queue is not carried: the stage is idle and the queue empty by the rule above, and the clock's hold and busy time are fresh.
//!
//! Deadlines (the retry time, the restore wait) are carried as the ms left and rebased on the new copy's clock, which restarts.
//!
//! Layout of the bytes (all integers big-endian): the bound project, the restore, one byte for the deferred flag, the hooks' record. `VERSION` changes when it does.
//! The reader and the writer of the bytes are in `crate::carry`.
use super::{Host, ProjectService};
use crate::carry::{CarryIn, CarryOut};
use crate::current_project::CurrentProject;
use crate::dkp::Ignore;
use crate::module_restore::ModuleRestore;
use crate::project_work::Pending;
use dkrt_sdk::logk;

/// The layout of the carried bytes.
pub const VERSION: u16 = 4;

/// The most bytes `export` writes.
pub const EXPORT_MAX: usize =
    CurrentProject::EXPORT_MAX + ModuleRestore::EXPORT_MAX + 1 + 6 * 4 + 32;

impl<H: Host> ProjectService<H> {
    /// Write the state and the host's hooks' record into `out` (at least `EXPORT_MAX`): the count written.
    pub fn export_state(&self, out: &mut [u8]) -> usize {
        let now = self.host.now_ms();
        let hooks = self.host.hook_record().read(&self.host);
        let mut w = CarryOut::new(out);
        self.current.export(now, &mut w);
        self.restore.export(now, &mut w);
        w.u8(self.work.is_deferred() as u8);
        w.u32(hooks.slot_val);
        w.u32(hooks.slot_flag);
        w.u32(hooks.save_slot);
        w.u32(hooks.save_flag);
        w.bytes(&hooks.clear);
        w.bytes(&hooks.paste);
        w.u32(hooks.slot_stamp);
        w.u32(hooks.save_stamp);
        w.finish()
    }

    /// Take the bytes of `export_state` of a copy of the same layout and put its hooks' record into the host's. `None` (a first start) gives the start of a project that is named and
    /// unbound, or in a live job (the runtime's live job runs) one that the tick binds from the firmware's current slot; bytes that do not parse, or hold a value a file's checks refuse, give the same start with one `PROJECT_IGNORED` log line (slot 0x80, `Ignore::CarryDropped`) and one
    /// toast. The fields change in place. The result tells that a carry was taken (`false`: the start is fresh, bound or named as above).
    pub fn import_state(&mut self, from: Option<&[u8]>) -> bool {
        let taken = from.and_then(|bytes| self.take(bytes));
        if taken.is_none() {
            // A start during a live job (the runtime's live bring-up or reload) that took no carry (none handed over, or one the checks refused) binds from the firmware's current
            // slot: the project is already current and the stock setter does not run for it. At boot no job has run, so a start stays named and the setter's next call names the project.
            if self.host.live_job().phase != 0 {
                self.current.start_live();
            } else {
                self.current.start_unbound();
            }
            self.restore.start_empty();
            self.work.restore_deferred(false);
            // Carried state that was dropped is not silent: `None` is a first start (nothing was carried).
            if from.is_some() {
                let reason = Ignore::CarryDropped as u32;
                self.host
                    .log(logk::PROJECT_IGNORED, [0x80, reason, 0, 0, 0]);
                self.host.toast(reason);
            }
        }
        taken.is_some()
    }

    fn take(&mut self, bytes: &[u8]) -> Option<()> {
        let mut r = CarryIn::new(bytes);
        let now = self.host.now_ms();
        self.current.import(now, self.host.device(), &mut r)?;
        self.restore.import(now, &mut r)?;
        let deferred = r.flag()?;
        let record = Pending {
            slot_val: r.u32()?,
            slot_flag: r.u32()?,
            save_slot: r.u32()?,
            save_flag: r.u32()?,
            clear: r.bytes(16)?.try_into().ok()?,
            paste: r.bytes(16)?.try_into().ok()?,
            slot_stamp: r.u32()?,
            save_stamp: r.u32()?,
        };
        if !r.is_done() {
            return None;
        }
        self.work.restore_deferred(deferred);
        self.host.hook_record().put_back(&self.host, &record);
        Some(())
    }
}
