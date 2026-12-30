//! The take-down of a record: hooks and ticks (`uninstall_cf`, `stop_tick_once`, `quiesce_service`) and the registrations and jobs that `stop_record` drops.
use super::*;

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// The ColdFire part of `uninstall`: the hook sites back to stock and the slot words zero. A refusal when a site that a task below the UI task can be inside cannot be
    /// written yet (the gate names the task that does not wait): nothing was changed.
    pub(super) unsafe fn uninstall_cf(&mut self, rec: usize) -> Result<(), Refusal> {
        #[cfg(test)]
        if self.busy_restores > 0 {
            self.busy_restores -= 1;
            return Err(Refusal::Busy { task: 0 });
        }
        let parks = self.task_parks();
        self.installer.restore_gated(
            &self.p,
            rec as u8,
            &parks.gate(self.live()).in_op(self.logging_op()),
        )
    }

    /// The DSP part of `uninstall`: the DSP slots zero. False when the DSP does not take the clear.
    pub(super) unsafe fn uninstall_dsp(&mut self, rec: usize) -> bool {
        let area = if dsp::have_link() {
            dsp::area_base()
        } else {
            0
        };
        if let Some(seq) = self.dsp_install.clear_sequence(rec as u8, area) {
            if !crate::package::link::lk().run(Owner::Loader, &seq) {
                return false;
            }
        }
        self.dsp_install.restore(&self.p, rec as u8);
        true
    }

    /// Stop the tick of module record `rec` once; the address is kept for a reload that gives up.
    pub(super) unsafe fn stop_tick_once(&mut self, rec: usize) {
        if self.torn[rec] & TORN_TICK == 0 {
            self.saved_tick[rec] = crate::package::entry::tick_of(rec);
            crate::package::entry::stop_tick(rec);
            self.torn[rec] |= TORN_TICK;
        }
    }

    /// The start of a service's take-down: no new tick call, no resident query entry and no command. The package manager restores the entries (hook sites, slots) itself, after this and before
    /// it stops the service.
    pub(super) unsafe fn quiesce_service(&mut self, rec: usize) {
        crate::package::entry::stop_tick(rec);
        self.provs[rec - PROVIDER_BASE].take_down();
    }
}

/// What runs code of the file of record `rec`: the listing client, the worker jobs (`dk_job_post`), the I/O jobs and file writer, and the host commands. False while one
/// still runs (ask again). The queued jobs are dropped at once without `done` and a running one is cancelled, also while a command keeps the answer false, so only a
/// take-down or a load that cannot be given up calls it. Repeatable.
/// A queued job's `step` and `done` point into the file's block, so this runs before the block is freed: by the unload, by a load that replaces the record, and by
/// `fail`, for every file whose `init` ran (a job posted by `init` stays queued when the commit then refuses).
pub(super) unsafe fn retire_jobs(rec: usize) -> bool {
    // read first: a command that returns after this may have posted a job, which the next call drops
    let idle = crate::package::module_cmds::in_flight(rec as u8 + 1) == 0;
    // all three run: each one only cancels, and a later call finishes what is still running
    let files = crate::package::files::retire(rec);
    let jobs = crate::package::resident::worker::retire(rec);
    let sdk = retire_sdk(rec);
    files && jobs && sdk && idle
}

/// What the code of record `rec` (range `[base, base + size)`) registered in the resident tables, undone: its sinks, SysEx commands, `core/dsp-link` tick callback, poll
/// functions and unload observers. Nothing may point into the range afterwards. Idempotent; `stop_record` runs it after `fini` and `fail` after a refused load.
pub(super) unsafe fn drop_registrations(rec: usize, base: u32, size: u32) {
    // a sink it set is released with it, with or without a `fini`; nothing may point into its range
    crate::package::resident::dlog::release_sinks(rec);
    crate::package::resident::dlog::sink_drop(base, base.wrapping_add(size));
    // the SysEx commands it registered are released with it
    crate::package::module_cmds::release_cmds(rec as u8 + 1);
    drop_tick_cb(base, size);
    crate::package::resident::api::poll_drop_range(base, size);
}

/// After a module's `fini`: no per-block callback of `core/dsp-link` may point into its memory (a module that forgot to clear it).
unsafe fn drop_tick_cb(base: u32, size: u32) {
    // `core/dsp-link`: clears the per-block callback when it points into [lo, hi); 0 when the module is not in the image.
    let a = crate::package::resident::links::dl_tick_cb_drop();
    if a != 0 {
        let f: unsafe extern "C" fn(u32, u32) =
            dkrt_abi::dev_fn!(dkrt_abi::dev_addr::DevAddr::of_fn(a).get());
        f(base, base.wrapping_add(size));
    }
}

/// The module `rec` is going away (an unload or a rollback): its I/O jobs end without `done`, and a file it was writing is dropped. False: an
/// I/O step of it is running (it is cancelled); the caller keeps the module's memory (`E_BUSY`) until a later call returns true.
pub(crate) unsafe fn retire_sdk(rec: usize) -> bool {
    if !crate::package::resident::io::retire(rec) {
        return false;
    }
    crate::package::resident::store_writer::retire(rec as u8 + 1);
    true
}
