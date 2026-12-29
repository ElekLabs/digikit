//! The one place a record's code is ended (`Loader::stop_record`) and its memory given back (`Loader::free_stopped`), and the smaller `free_unstarted` for a record
//! that never started.
use super::*;

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// The stop of record `rec`, after a service's `quiesce_service`: new commands refused, the jobs retired (the queued ones dropped at once, a running one
    /// cancelled), tick stopped, DSP quiesced, the UI withdrawn, `fini`, the registrations dropped and the role undone. The block stays (`free_stopped`). `E_BUSY`
    /// while a job or a command still runs, the DSP does not clear or the processor does not retire: it comes before `fini`, the caller asks again, and the record is
    /// never given back.
    pub(super) unsafe fn stop_record(&mut self, rec: usize) -> i32 {
        let module = rec < PROVIDER_BASE;
        // the listing client and the I/O jobs of a module or a service file go before its code does; a queued job's `done` must not point into freed code.
        // A way here that did not pass the live job's drain (a failed DSP part) still has its commands open
        crate::package::module_cmds::set_draining(rec as u8 + 1, true);
        self.torn[rec] |= TORN_LEAVING;
        if !retire_jobs(rec) {
            return E_BUSY;
        }
        if module {
            // an intro of this module that has not run `done` yet: `done` must not point into freed code
            crate::package::resident::intro::discard(rec);
            // the record's next module has opened no settings
            crate::package::settings_reload::note_unloaded(rec);
        }
        let m: &Module = records::module(rec);
        if module {
            // 1. clear the tick (one aligned store) so no new call starts; the UI task, where it runs, is this task. The address is kept for a reload that gives up.
            self.stop_tick_once(rec);
        }
        // DSP rows must be invalidated before fini can mutate/release module state.
        if !dsp::quiesce(rec) {
            return E_BUSY;
        }
        let processor = self.retire_processor(rec);
        if processor != OK {
            return processor;
        }
        crate::package::module_ui::withdraw(rec);
        if module {
            crate::package::bindings::withdraw(rec);
            crate::package::declarations::withdraw(rec);
        }
        crate::package::menu_rows::withdraw(rec);
        // fini, after it nothing of the record can be given back to the job
        self.torn[rec] |= TORN_STOPPED;
        if m.fini != 0 {
            let ctx = crate::package::entry::ctx_ptr(rec);
            self.m.enter_fini(rec, m.fini, ctx);
        }
        drop_registrations(rec, m.base, m.size);
        // the unload observers end what they hold for the module (`dkrt_unload_observer_add`): the code and memory are still there, but nothing may call into the module
        crate::package::resident::api::notify_unload(rec, m.base, m.size);
        // the machine row first, then the DSP voice rows, then the range in the DSP area
        (RoleSteps::<P, M, R>::of(self.roles[rec] as u32).undo)(self, rec);
        self.r.remove(rec);
        OK
    }

    /// The memory of the stopped record `rec`: the reg block, the DSP range and the block freed, the resident cells cleared and the entry unbound. The caller has
    /// checked that nothing still runs (`cannot_retire`).
    pub(super) unsafe fn free_stopped(&mut self, rec: usize) {
        let module = rec < PROVIDER_BASE;
        if module {
            if let Some(record) = records::index().get(rec) {
                record.clear_reg();
            }
            let committed = crate::package::collect::release(rec);
            if committed != 0 {
                self.m.free(DevAddr::new(committed));
            }
        }
        dsp::release_range(rec);
        self.free_block(rec);
        crate::package::entry::unbind(rec);
        self.torn[rec] = 0;
        if module {
            let b = crate::package::resident::boot::info();
            b.unloads = b.unloads.wrapping_add(1);
        }
    }

    /// The memory of record `rec` when its code never ran or `fail` already undid what it did: the block is freed, the record unused and its entries unbound. The caller has
    /// checked that nothing still runs (`cannot_retire`) and cancelled the DSP reservation.
    pub(super) unsafe fn free_unstarted(&mut self, rec: usize) {
        self.free_block(rec);
        crate::package::entry::unbind(rec);
    }

    /// The block of record `rec` back to the arena, and the record unused. The module's `ModuleRecord` lies in the block: its row is copied out and the record is withdrawn from
    /// the index first, so nothing looks it up once the block is free; a module keeps its row in an image-less record (`keep_unloaded`).
    unsafe fn free_block(&mut self, rec: usize) {
        let base = records::module(rec).base;
        // the module's entry is copied out before its record goes with the block
        let gone = records::index().get(rec).map(|r| r.entry().clone());
        records::index().release(rec);
        self.m.free(DevAddr::new(base));
        if let Some(m) = records::module_mut(rec) {
            // a service file's record: a module's went with its block
            m.used = 0;
        }
        if let Some(gone) = gone {
            self.keep_unloaded(rec, &gone);
        }
        self.changes = self.changes.wrapping_add(1);
    }
}
