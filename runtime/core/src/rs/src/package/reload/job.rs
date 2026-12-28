//! The live job: one job with three operations (load, unload, reload), run by `poll` one step per UI pass over `Ops`.
use super::Change;
use crate::package::refusal_detail::*;
use dkrt_sdk::*;

/// What the live job asks of the system, one call per step. `op` is `LIVE_LOAD`, `LIVE_UNLOAD` or `LIVE_RELOAD`; a module of a load has no record yet (`None`). The real one (`RealOps`) calls the loader, the services and the boot record; a host test scripts it.
pub trait Ops {
    /// The record and selection index of the loaded content module that came from `path`; for a loaded service (a provider record, `is_service`) its record and no selection index.
    unsafe fn find(&mut self, path: *const u8) -> Option<(usize, usize)>;
    /// Is `path` the file of a loaded service (a provider record)? Only a reload takes it: a service is loaded by its consumers and not unloaded by the job.
    unsafe fn is_service(&mut self, path: *const u8) -> bool;
    /// The selection index a load of the file at `path` takes (`boot::live_index`), or `E_SEL_COUNT`.
    unsafe fn alloc_index(&mut self, path: *const u8) -> Result<usize, i32>;
    /// The refusals before anything changes: `reload::refusal` over the facts of the system (safe mode, an open upload or a card transfer), and for the module `rec` (an
    /// unload or a reload) its menus and the services' `Provider::can_stop` (asked by the manager). For a service record: the menus of every consumer, a DSP part in the closure
    /// (`E_BOOT_ONLY`: a restart reloads it) and the `can_stop` of the closure.
    unsafe fn refusal(&mut self, rec: Option<usize>) -> Option<i32>;
    /// The checks of the file before anything changes: `Loader::reload_check` of a reload (`Loader::provider_check` for a service), `Loader::live_check_load` of a load at index `k`.
    /// An unload has no file to check.
    unsafe fn check(&mut self, op: u32, rec: usize, k: usize, path: *const u8) -> i32;
    /// Why the last `check` refused (`RefusalDetail::word`: the rule, the package and the need or pool), and none until the next refusal. Called after every check.
    unsafe fn refusal_detail(&mut self) -> u32 {
        0
    }
    /// The reload phase (`CoreApi::live_op`) of the module with this owner (record index + 1), or off (0).
    fn phase(&mut self, owner: u8);
    /// `Loader::reload_quiesce`; for a service record, of every member of its closure.
    unsafe fn quiesce(&mut self, rec: usize) -> i32;
    /// `Loader::reload_abort`: the old module gets its tick and commands back; false when its `fini` ran. For a service record: every member gets them back, false when a member
    /// is down (or a restore of the closure waits).
    unsafe fn abort(&mut self, rec: usize) -> bool;
    /// Is module record `rec` (for a service record: any consumer) held since the refusal was read (`dkrt_menu_built`: a SETTINGS page of the module opened)? The drain lasts many UI passes, and a
    /// page opened meanwhile has rows in the module's code, so the job asks again right before the teardown.
    unsafe fn menu_built(&mut self, rec: usize) -> bool;
    /// `Rt::unload`: the manager takes the module and its consumers down.
    unsafe fn unload(&mut self, rec: usize) -> Change;
    /// The teardown and the load of a service reload (`Rt::reload_closure`), asked again each pass until it is over: the consumers and the service go down and
    /// come back from the new file, and the services hear `on_loaded` of each module. After a failure `abort` says whether a member is down.
    unsafe fn reload_service(&mut self, rec: usize, path: *const u8) -> Change;
    /// Complete a processor retirement already sent even if a live job is interrupted.
    unsafe fn retain_unload(&mut self, _rec: usize) -> bool {
        false
    }
    /// Does the DSP loader hold a module it could not release? Permanent until the next boot.
    unsafe fn dsp_retained(&mut self, rec: usize) -> bool;
    /// How far the DSP loader has got with its loads (a counter that moves with every image or row it sends and every load it starts).
    unsafe fn dsp_progress(&mut self) -> u32;
    /// The boot record's view of the module goes to INIT (`boot::begin_live`).
    unsafe fn begin_load(&mut self, k: usize);
    /// `Loader::reload_load` of a reload (into record `rec`), `Loader::live_load` of a load (into a free record at index `k`), and the boot record's account of the result.
    unsafe fn load(&mut self, op: u32, rec: usize, k: usize, path: *const u8) -> i32;
    /// Do the facts of the system still let a service be taken down (`refusal::refusal` of a load: above all, the transport is stopped)? Asked before each
    /// `sweep`, as the job asked at its start.
    unsafe fn may_sweep(&mut self) -> bool;
    /// `Rt::sweep`: the end of a change takes down the services nothing needs that may leave. `E_BUSY` while it must be asked again.
    unsafe fn sweep(&mut self) -> i32;
    /// The end state of an unload: the index is free again (`Loader::retire_index`) and the module's record says UNLOADED (the row of the image-less record `Loader::keep_unloaded` keeps).
    unsafe fn unloaded(&mut self, k: usize);
    /// The end state of a load that failed: the index is free again and its row says why (`boot::account_load`, `RealOps::load`: a failed load that replaced the record of the index keeps one for the row).
    unsafe fn retire(&mut self, k: usize);
    /// The DSP part of the new file: `None` while it goes on, else its result (the row of the module's entry).
    unsafe fn dsp_result(&mut self, k: usize) -> Option<i32>;
    /// Give up the DSP part (`Loader::cancel_dsp`): the transfer is taken down as a failed one is, and the module is torn down.
    unsafe fn cancel_dsp(&mut self, rec: usize, code: i32) -> bool;
    /// Every service: `DspPart::loaded` of module record `rec` (a module with no DSP gets it here; one with DSP got it from the DSP loader).
    unsafe fn on_loaded(&mut self, rec: usize);
    /// The end of a job that got past the checks, whatever the result: `Provider::reload_done` on every service (placeholders freed, the machine rows of a module that is not
    /// back written as gap rows, the machine list rebuilt), and the counter when the module was loaded or torn down (`changed`). A refusal before the checks skips it:
    /// nothing was touched.
    unsafe fn finish(&mut self, ok: bool, changed: bool);
    /// The block count, `None` without a block clock.
    fn blocks(&mut self) -> Option<u32>;
    /// Number a new operation for the lifecycle events (`Rt::next_op`): the job takes one when it is queued and keeps it to its end.
    unsafe fn next_op(&mut self) -> u32;
    /// The module of the file at `path` was unloaded as an unload job asked; only the user queues one.
    unsafe fn removed(&mut self, _path: &[u8]) {}
    /// The job runs as operation `op` (`Rt::enter_op`): called at each pass until the job ends.
    unsafe fn enter_op(&mut self, op: u32);
    /// The job ended (`Rt::leave_op`).
    unsafe fn leave_op(&mut self);
}

/// Where the job is (`RELOAD_STATE` step byte).
pub mod step {
    pub const IDLE: u8 = 0;
    pub const CHECK: u8 = 1;
    pub const QUIESCE: u8 = 2;
    pub const UNLOAD: u8 = 3;
    pub const LOAD: u8 = 4;
    pub const DSP: u8 = 5;
    pub const DONE: u8 = 6;
}

/// Blocks (1500 a second) a wait may take before the job gives up: the drain, the teardown and the DSP part each.
const WAIT_BLOCKS: u32 = 6000;
/// UI passes for the same, counted whatever the block clock says: a stalled or missing clock still ends the wait (the UI loop runs 30 to 120 passes a second).
const WAIT_PASSES: u32 = 1800;

/// The record of a load before its file is in one (and after a load that failed).
const NO_REC: usize = usize::MAX;

/// One live job at a time. `poll` runs one step per UI pass and never waits.
///
/// The steps of each operation: load CHECK, LOAD, DSP (a module with a DSP part), DONE; unload CHECK, QUIESCE, UNLOAD, DONE; reload CHECK, QUIESCE, UNLOAD, LOAD, DSP, DONE. The reload
/// of a service has CHECK, QUIESCE (every member of the closure), UNLOAD (the one call that takes the closure down and brings it back, `service.rs`), DONE.
pub struct Job {
    pub step: u8,
    /// 0 none yet, 1 queued or running, 2 finished.
    pub phase: u8,
    /// The load status of the new file, or the refusal.
    pub result: i32,
    /// The old module was torn down (its `fini` ran): the module is not loaded unless the new file loaded. A refusal or an abort before that leaves the old module running.
    /// Always false for a load.
    pub torn: bool,
    /// `LIVE_LOAD`, `LIVE_UNLOAD` or `LIVE_RELOAD` of the last job (0: none yet).
    pub op: u8,
    /// Counts the jobs queued; the job these fields describe is this one.
    pub serial: u32,
    /// The serial and result of the last job that finished: the job that started after it overwrote `phase` and `result`.
    pub done_serial: u32,
    pub done_result: i32,
    path: [u8; 64],
    rec: usize,
    sel: usize,
    start: Option<u32>,
    passes: u32,
    /// `Ops::dsp_progress` at the last pass of the DSP wait.
    progress: u32,
    /// The refusals before the file's own checks passed (`check` runs them once; a busy answer of the checks asks again on a later pass).
    pre: bool,
    /// The queued op carried `LIVE_MORE`: the end of this job is not the end of the change.
    more: bool,
    /// The old copy is on its way out (`Change::Waiting`): nothing of it can be given back.
    waiting: bool,
    /// The job's own work ended and it waits for the services that leave.
    sweeping: bool,
    /// The last job of the change ended OK and carried `LIVE_MORE`, so no sweep has run for it.
    open: bool,
    /// UI passes since that job ended with no next one: a caller that gives its change up does not keep it open.
    gap: u32,
    /// Why the job was refused (`RefusalDetail::word`), 0 for a job that was not; the events of the refusal carry it.
    detail: u32,
    /// Which step the log has a begin of ([`JobTrace`]).
    trace: JobTrace,
}

/// What `poll` reads about the operation: a load has no old module, an unload no new file.
fn is_load(op: u8) -> bool {
    op as u32 == LIVE_LOAD
}
fn is_unload(op: u8) -> bool {
    op as u32 == LIVE_UNLOAD
}
fn is_reload(op: u8) -> bool {
    op as u32 == LIVE_RELOAD
}

use crate::package::records::is_service_rec;

mod service;
mod trace;

use trace::JobTrace;

impl Job {
    /// A job in a given state, for the tests of `state` and `poll`'s readers.
    #[cfg(test)]
    pub(super) fn in_state(step: u8, phase: u8, result: i32, torn: bool, op: u8) -> Job {
        Job {
            step,
            phase,
            result,
            torn,
            op,
            ..Job::new()
        }
    }

    /// UI passes a wait may take before the job gives up.
    #[cfg(test)]
    pub(super) const fn wait_passes() -> u32 {
        WAIT_PASSES
    }

    pub const fn new() -> Job {
        Job {
            step: step::IDLE,
            phase: 0,
            result: OK,
            torn: false,
            op: 0,
            serial: 0,
            done_serial: 0,
            done_result: OK,
            path: [0; 64],
            rec: NO_REC,
            sel: 0,
            start: None,
            passes: 0,
            progress: 0,
            pre: false,
            more: false,
            waiting: false,
            sweeping: false,
            open: false,
            gap: 0,
            detail: 0,
            trace: JobTrace::new(),
        }
    }

    /// Queue job `op` for the module at `path` (NUL terminated, at most 63 bytes): a load of a file that no loaded module came from, or an unload or a reload of the module
    /// loaded from that path. `OK`; `E_BUSY` while one is queued or running; `E_MSG` for a path that does not fit or an unknown `op`; `E_RELOAD_RETAINED` while the DSP loader holds
    /// a module it could not release (restart the device); `E_FORMAT` for a load or an unload of the file of a service (a service is reloaded, with its consumers); `E_NOT_FOUND` when an unload or a reload names a path no loaded content module
    /// came from; `E_LOADED` when a load names the path of a loaded module.
    pub unsafe fn queue<O: Ops>(&mut self, o: &mut O, op: u32, path: *const u8) -> i32 {
        let r = self.accept(o, op, path);
        // a caller gives up on a refused load or unload, so its change is over: the earlier jobs' services leave (a busy slot is asked again)
        if r != OK && r != E_BUSY && op & !LIVE_MORE != LIVE_RELOAD && self.open {
            self.open = false;
            self.sweeping = true;
            self.wait_restart(o);
        }
        r
    }

    /// Whether `poll` has a step to run: a queued job, or the sweep owed after a refused `queue`.
    pub fn pending(&self) -> bool {
        self.phase == 1 || self.sweeping
    }

    /// Whether a change is under way: a job or its sweep, or the gap between a `LIVE_MORE` job that ended and the next one (at most `WAIT_PASSES` of `idle_pass`).
    pub fn change_pending(&self) -> bool {
        self.pending() || (self.open && self.gap < WAIT_PASSES)
    }

    /// One UI pass with nothing to run.
    pub fn idle_pass(&mut self) {
        if self.open {
            self.gap = self.gap.saturating_add(1);
        }
    }

    unsafe fn accept<O: Ops>(&mut self, o: &mut O, op: u32, path: *const u8) -> i32 {
        if self.phase == 1 {
            return E_BUSY;
        }
        let more = op & LIVE_MORE != 0;
        let op = op & !LIVE_MORE;
        if op != LIVE_LOAD && op != LIVE_UNLOAD && op != LIVE_RELOAD {
            return dkrt_sdk::proto::E_MSG;
        }
        let n = dkrt_abi::mem::cstr_len(path, 64);
        if n == 0 || n >= 64 {
            return dkrt_sdk::proto::E_MSG;
        }
        let service = o.is_service(path);
        if service && op != LIVE_RELOAD {
            return E_FORMAT;
        }
        let found = service || o.find(path).is_some();
        if op == LIVE_LOAD && found {
            return E_LOADED;
        }
        if op != LIVE_LOAD && !found {
            return E_NOT_FOUND;
        }
        let mut i = 0;
        while i < 64 {
            self.path[i] = if i < n { *path.add(i) } else { 0 };
            i += 1;
        }
        if self.phase == 2 {
            self.done_serial = self.serial;
            self.done_result = self.result;
        }
        self.serial = self.serial.wrapping_add(1);
        self.phase = 1;
        self.op = op as u8;
        self.step = step::CHECK;
        self.result = OK;
        self.torn = false;
        self.rec = NO_REC;
        self.passes = 0;
        self.start = None;
        self.pre = false;
        self.more = more;
        self.sweeping = false;
        self.waiting = false;
        self.detail = 0;
        self.trace.queued(o.next_op());
        OK
    }

    /// The step answered `E_BUSY`: note it, then count the pass (`timed_out`).
    fn busy<O: Ops>(&mut self, o: &mut O) -> bool {
        self.trace.busy(self);
        self.timed_out(o)
    }

    /// One more pass of a wait: true when it has lasted too long, by the block count or, whatever that does, by the passes.
    fn timed_out<O: Ops>(&mut self, o: &mut O) -> bool {
        self.passes += 1;
        let blocks = match (self.start, o.blocks()) {
            (Some(a), Some(b)) => b.wrapping_sub(a) > WAIT_BLOCKS,
            _ => false,
        };
        blocks || self.passes > WAIT_PASSES
    }

    fn wait_restart<O: Ops>(&mut self, o: &mut O) {
        self.start = o.blocks();
        self.passes = 0;
    }

    /// The job ended before anything changed: a refusal or a failed check. A refused job ends the change too, so the earlier jobs' services leave.
    unsafe fn refused<O: Ops>(&mut self, o: &mut O, result: i32) {
        if self.detail == 0 {
            self.detail = RefusalDetail::new(RULE_OTHER, 0xff, result as u32).word();
        }
        self.result = result;
        if is_reload(self.op) {
            return self.done();
        }
        self.change_over(o);
    }

    /// The job ends with `result` after its checks: a load that did not come up frees its index, the services hear the end (`finish`), the phase is off.
    unsafe fn end<O: Ops>(&mut self, o: &mut O, result: i32, ok: bool) {
        if is_load(self.op) && !ok {
            o.retire(self.sel);
        }
        o.finish(ok, self.torn);
        o.phase(0);
        self.result = result;
        // a job that did not end well ends the change, whether or not more were to follow
        if is_reload(self.op) || (self.more && ok) {
            self.open |= self.more && ok;
            self.gap = 0;
            return self.done();
        }
        self.change_over(o);
    }

    /// The services that nothing needs now may leave, and the job ends when they have.
    unsafe fn change_over<O: Ops>(&mut self, o: &mut O) {
        self.open = false;
        self.sweeping = true;
        self.wait_restart(o);
        self.sweep(o);
    }

    fn done(&mut self) {
        self.sweeping = false;
        self.step = step::DONE;
        self.phase = 2;
    }

    /// A refused, failed or busy take-down does not change the job's result: after the wait's limit the job ends and the manager goes on alone.
    unsafe fn sweep<O: Ops>(&mut self, o: &mut O) {
        if !o.may_sweep() || o.sweep() != E_BUSY || self.busy(o) {
            self.done();
        }
    }

    /// The first step: nothing changes before the refusals and the checks pass, and a refusal ends the job with everything as it was. The path is looked up again (the module may
    /// be gone, or have come, since the queue).
    #[inline(never)]
    unsafe fn check<O: Ops>(&mut self, o: &mut O) {
        let path = self.path.as_ptr();
        if !self.pre {
            let found = o.find(path);
            let mut rec = None;
            if is_load(self.op) {
                if found.is_some() {
                    return self.refused(o, E_LOADED);
                }
                match o.alloc_index(path) {
                    Ok(k) => self.sel = k,
                    Err(e) => return self.refused(o, e),
                }
            } else {
                match found {
                    Some((r, k)) => {
                        self.rec = r;
                        self.sel = k;
                        rec = Some(r);
                    }
                    None => return self.refused(o, E_NOT_FOUND),
                }
                // the phase is on for the checks of a reload too: the services leave the module's own rows out of "used by another module" (types, rows); a service has no rows of its own
                if is_reload(self.op) && !is_service_rec(self.rec) {
                    o.phase(self.rec as u8 + 1);
                }
            }
            // a load has no record yet
            if rec.is_some_and(|r| o.dsp_retained(r)) {
                o.phase(0);
                return self.refused(o, E_RELOAD_RETAINED);
            }
            if let Some(r) = o.refusal(rec) {
                // a service says busy while work is in flight (`can_stop`, `can_detach`): nothing changed, the refusals are asked again on a later pass while the service's tick runs
                if r == E_BUSY {
                    if self.passes == 0 {
                        self.wait_restart(o);
                    }
                    if !self.busy(o) {
                        return;
                    }
                }
                o.phase(0);
                return self.refused(o, r);
            }
            self.pre = true;
            self.wait_restart(o);
        }
        if !is_unload(self.op) {
            let r = o.check(self.op as u32, self.rec, self.sel, path);
            self.detail = o.refusal_detail();
            if r == E_BUSY && !self.busy(o) {
                // the store was busy: nothing changed, the checks run again on a later pass
                return;
            }
            if r != OK {
                o.phase(0);
                return self.refused(o, r);
            }
        }
        if is_load(self.op) {
            o.begin_load(self.sel);
            self.wait_restart(o);
            self.step = step::LOAD;
        } else {
            self.wait_restart(o);
            self.step = step::QUIESCE;
        }
    }

    /// The UNLOAD step of a module.
    unsafe fn unload<O: Ops>(&mut self, o: &mut O) {
        match o.unload(self.rec) {
            Change::Over(OK) => {
                self.torn = true;
                if is_unload(self.op) {
                    o.unloaded(self.sel);
                    o.removed(&self.path[..dkrt_abi::mem::cstr_len(self.path.as_ptr(), 64)]);
                    self.end(o, OK, true);
                } else {
                    o.begin_load(self.sel);
                    self.wait_restart(o);
                    self.step = step::LOAD;
                }
            }
            // held for a restart
            Change::Over(r) => {
                self.torn = true;
                self.end(o, r, false);
            }
            // no budget of the job's own: the manager bounds the wait. A DSP loader that holds rows it could not clear is permanent: say so at once.
            Change::Waiting => {
                self.waiting = true;
                if o.dsp_retained(self.rec) {
                    self.torn = true;
                    self.end(o, E_RELOAD_RETAINED, false);
                }
            }
            Change::Unchanged(r) => {
                if r != E_BUSY || o.dsp_retained(self.rec) || self.busy(o) {
                    // the old module is whole and gets its tick and commands back
                    if o.retain_unload(self.rec) {
                        self.end(o, E_RELOAD_RETAINED, false);
                    } else {
                        o.abort(self.rec);
                        let retained = o.dsp_retained(self.rec);
                        self.end(o, if retained { E_RELOAD_RETAINED } else { r }, false);
                    }
                }
            }
        }
    }

    /// One step. Called once per UI pass (`dkrt_tick`). The log gets the begin of a step when the job reaches it and its end when the job leaves it.
    pub unsafe fn poll<O: Ops>(&mut self, o: &mut O) {
        if self.phase != 1 {
            // the sweep of a refused `queue`: no job, so no log step
            if self.sweeping {
                self.sweep(o);
            }
            return;
        }
        let mut trace = self.trace;
        o.enter_op(trace.op());
        trace.sync(self);
        self.poll_step(o);
        trace.sync(self);
        self.trace = trace;
        if self.phase == 2 {
            o.leave_op();
        }
    }

    unsafe fn poll_step<O: Ops>(&mut self, o: &mut O) {
        let path = self.path.as_ptr();
        if self.sweeping {
            self.sweep(o);
        } else if self.step == step::CHECK {
            self.check(o);
        } else if self.step == step::QUIESCE {
            let r = o.quiesce(self.rec);
            if r == OK {
                self.wait_restart(o);
                self.step = step::UNLOAD;
            } else if r != E_BUSY || self.busy(o) {
                // the drain did not end: nothing was freed, the old module gets its tick and commands back
                o.abort(self.rec);
                self.end(o, r, false);
            }
        } else if self.step == step::UNLOAD {
            if !self.torn && !self.waiting && o.menu_built(self.rec) {
                // a page of the module's menus was built during the drain: nothing was freed, the old module gets its tick and commands back
                if o.retain_unload(self.rec) {
                    self.end(o, E_RELOAD_RETAINED, false);
                } else {
                    o.abort(self.rec);
                    self.end(o, E_RELOAD_MENUS, false);
                }
                return;
            }
            if is_service_rec(self.rec) {
                return self.reload_service(o);
            }
            self.unload(o);
        } else if self.step == step::LOAD {
            let r = o.load(self.op as u32, self.rec, self.sel, path);
            if is_load(self.op) {
                // the loader chose the record
                self.rec = o.find(path).map_or(NO_REC, |f| f.0);
            }
            if r == OK {
                o.on_loaded(self.rec);
                self.end(o, OK, true);
            } else if r == LOADING {
                self.wait_restart(o);
                self.progress = o.dsp_progress();
                self.step = step::DSP;
            } else if r == E_BUSY && !self.busy(o) {
                // the install found a task not parked: nothing changed, the load runs again on a later pass
            } else {
                self.end(o, r, false);
            }
        } else if self.step == step::DSP {
            match o.dsp_result(self.sel) {
                Some(r) => self.end(o, r, r == OK),
                None => {
                    // one budget for a stalled load, not for a slow one: the loader's own guard restarts after the image and each row, so the wait does too
                    let p = o.dsp_progress();
                    if p != self.progress {
                        self.progress = p;
                        self.wait_restart(o);
                    } else if self.timed_out(o) {
                        // the DSP loader can take a load down (the way it does when a load fails): no transfer outlives the job
                        if o.cancel_dsp(self.rec, E_DSP_XFER) {
                            self.end(o, E_DSP_XFER, false);
                        } else {
                            // it ended meanwhile: the next pass reads its result
                            self.wait_restart(o);
                        }
                    }
                }
            }
        }
    }
}
