//! Host tests of the live job over a scripted system (`Script`); the cases are in `tests/` by operation.
use super::*;
use crate::fake_platform::FakePlatform;
use dkrt_sdk::*;

// ---- the job over a scripted system ------------------------------------------------------------------------------------------

/// What the fake system answers, and what the job asked of it, in order.
struct Script {
    /// A job logs through the runtime's channels (`dlog`), which hold the device address of a sink in the map of the test that set it: a script holds the test lock (shared by the
    /// scripts of one test) for its life, so no other test has a sink set while a job runs.
    _lock: std::rc::Rc<std::sync::MutexGuard<'static, ()>>,
    found: Option<(usize, usize)>,
    /// The index a load is given (`Ops::alloc_index`).
    alloc: Result<usize, i32>,
    refusal: Option<i32>,
    /// `refusal` answers `E_BUSY` this many times first (`u32::MAX`: always).
    refusal_busy: u32,
    check: i32,
    /// The detail word the refused check gave.
    check_detail: u32,
    /// `quiesce` answers `E_BUSY` this many times, then `OK` (`u32::MAX`: always busy).
    quiesce_busy: u32,
    /// `unload` answers `E_BUSY` this many times, then `OK`.
    unload_busy: u32,
    /// Whether the old module can still be given back (`fini` has not run).
    can_abort: bool,
    load: i32,
    /// `check` and `load` answer `E_BUSY` this many times first (`u32::MAX`: always).
    check_busy: u32,
    load_busy: u32,
    /// The DSP part answers `None` this many polls, then this result.
    dsp: (u32, i32),
    /// Whether `cancel_dsp` finds a load to take down.
    cancels: bool,
    service: bool,
    torn_seen: bool,
    /// The DSP loader holds a module it could not release.
    retained: bool,
    /// `dsp_progress` moves on every call (a slow load that goes on).
    progressing: bool,
    progress: u32,
    log: Vec<&'static str>,
    phase_on: bool,
    now: Option<u32>,
    /// The block clock never advances.
    stalled: bool,
    /// `menu_built` answers true from this many calls on (`u32::MAX`: never).
    menu_after: u32,
    /// `reload_service` answers `E_BUSY` this many times, then `service_result`.
    service_busy: u32,
    service_result: i32,
    /// `retain_unload` finds an irreversible processor retirement already sent.
    retains: bool,
    sweeps: u32,
    sweep_busy: u32,
    /// The transport plays by the time the job asks before a sweep.
    plays_at_end: bool,
    /// The operation numbers handed out, and the one the job runs as now.
    ops_made: u32,
    op_now: u32,
    /// What `queued_load` and `removed` were told, in order: (removed, path).
    told: Vec<(bool, Vec<u8>)>,
}

impl Script {
    fn new() -> Script {
        Script {
            _lock: crate::test_lock::lock_shared_with_package(),
            found: Some((2, 5)),
            alloc: Ok(5),
            refusal: None,
            refusal_busy: 0,
            check: OK,
            check_detail: 0,
            quiesce_busy: 0,
            unload_busy: 0,
            can_abort: true,
            load: OK,
            check_busy: 0,
            load_busy: 0,
            dsp: (0, OK),
            cancels: true,
            service: false,
            torn_seen: false,
            retained: false,
            progressing: false,
            progress: 0,
            log: Vec::new(),
            phase_on: false,
            now: Some(0),
            stalled: false,
            menu_after: u32::MAX,
            service_busy: 0,
            service_result: OK,
            ops_made: 0,
            op_now: 0,
            retains: false,
            sweeps: 0,
            sweep_busy: 0,
            plays_at_end: false,
            told: Vec::new(),
        }
    }
}

impl Ops for Script {
    unsafe fn queued_load(&mut self, path: &[u8]) {
        self.told.push((false, path.to_vec()));
    }
    unsafe fn removed(&mut self, path: &[u8]) {
        self.told.push((true, path.to_vec()));
    }
    unsafe fn find(&mut self, _: *const u8) -> Option<(usize, usize)> {
        self.log.push("find");
        self.found
    }
    unsafe fn is_service(&mut self, _: *const u8) -> bool {
        self.service
    }
    unsafe fn dsp_retained(&mut self) -> bool {
        self.retained
    }
    unsafe fn dsp_progress(&mut self) -> u32 {
        if self.progressing {
            self.progress += 1;
        }
        self.progress
    }
    unsafe fn cancel_dsp(&mut self, _: usize, _: i32) -> bool {
        self.log.push("cancel dsp");
        self.cancels
    }
    unsafe fn alloc_index(&mut self, _: *const u8) -> Result<usize, i32> {
        self.log.push("alloc");
        self.alloc
    }
    unsafe fn refusal(&mut self, rec: Option<usize>) -> Option<i32> {
        self.log.push(if rec.is_some() {
            "refusal"
        } else {
            "refusal load"
        });
        if self.refusal_busy > 0 {
            self.refusal_busy = if self.refusal_busy == u32::MAX {
                u32::MAX
            } else {
                self.refusal_busy - 1
            };
            return Some(E_BUSY);
        }
        self.refusal
    }
    unsafe fn refusal_detail(&mut self) -> u32 {
        self.check_detail
    }
    unsafe fn check(&mut self, _: u32, _: usize, _: usize, _: *const u8) -> i32 {
        self.log.push("check");
        if self.check_busy > 0 {
            self.check_busy = if self.check_busy == u32::MAX {
                u32::MAX
            } else {
                self.check_busy - 1
            };
            return E_BUSY;
        }
        self.check
    }
    fn phase(&mut self, owner: u8) {
        self.phase_on = owner != 0;
        self.log
            .push(if owner != 0 { "phase on" } else { "phase off" });
    }
    unsafe fn quiesce(&mut self, _: usize) -> i32 {
        self.log.push("quiesce");
        if self.quiesce_busy == 0 {
            OK
        } else {
            if self.quiesce_busy != u32::MAX {
                self.quiesce_busy -= 1;
            }
            E_BUSY
        }
    }
    unsafe fn abort(&mut self, _: usize) -> bool {
        self.log.push("abort");
        self.can_abort
    }
    unsafe fn menu_built(&mut self, _: usize) -> bool {
        if self.menu_after == 0 {
            return true;
        }
        if self.menu_after != u32::MAX {
            self.menu_after -= 1;
        }
        false
    }
    unsafe fn unload(&mut self, _: usize) -> i32 {
        self.log.push("unload");
        if self.unload_busy == 0 {
            OK
        } else {
            self.unload_busy -= 1;
            E_BUSY
        }
    }
    unsafe fn may_sweep(&mut self) -> bool {
        !self.plays_at_end
    }
    unsafe fn sweep(&mut self) -> i32 {
        self.sweeps += 1;
        if self.sweep_busy == 0 {
            OK
        } else {
            self.sweep_busy -= 1;
            E_BUSY
        }
    }
    unsafe fn retain_unload(&mut self, _: usize) -> bool {
        self.log.push("retain unload");
        self.retains
    }
    unsafe fn reload_service(&mut self, _: usize, _: *const u8) -> i32 {
        self.log.push("reload service");
        if self.service_busy > 0 {
            self.service_busy = if self.service_busy == u32::MAX {
                u32::MAX
            } else {
                self.service_busy - 1
            };
            return E_BUSY;
        }
        self.service_result
    }
    unsafe fn begin_load(&mut self, _: usize) {
        self.log.push("begin load");
    }
    unsafe fn load(&mut self, op: u32, _: usize, k: usize, _: *const u8) -> i32 {
        self.log.push("load");
        if self.load_busy > 0 {
            self.load_busy = if self.load_busy == u32::MAX {
                u32::MAX
            } else {
                self.load_busy - 1
            };
            return E_BUSY;
        }
        // the loader chose a record for a load that got as far as a record
        if op == LIVE_LOAD && (self.load == OK || self.load == LOADING) {
            self.found = Some((2, k));
        }
        self.load
    }
    unsafe fn unloaded(&mut self, _: usize) {
        self.log.push("unloaded");
    }
    unsafe fn retire(&mut self, _: usize) {
        self.log.push("retire");
    }
    unsafe fn dsp_result(&mut self, _: usize) -> Option<i32> {
        self.log.push("dsp");
        if self.dsp.0 == 0 {
            Some(self.dsp.1)
        } else {
            self.dsp.0 -= 1;
            None
        }
    }
    unsafe fn on_loaded(&mut self, _: usize) {
        self.log.push("on_loaded");
    }
    unsafe fn finish(&mut self, ok: bool, changed: bool) {
        self.log.push(if ok {
            "finish ok"
        } else if changed {
            "finish torn"
        } else {
            "finish failed"
        });
    }
    fn blocks(&mut self) -> Option<u32> {
        self.now
    }
    unsafe fn next_op(&mut self) -> u32 {
        self.ops_made += 1;
        self.ops_made
    }
    unsafe fn enter_op(&mut self, op: u32) {
        self.op_now = op;
    }
    unsafe fn leave_op(&mut self) {
        self.op_now = 0;
    }
}

/// Run a reload over `s` until it ends (at most 100000 polls); the final state.
fn run(s: &mut Script) -> (u8, i32, u8) {
    run_op(s, LIVE_RELOAD)
}

/// Run a load, an unload or a reload over `s` until it ends (at most 100000 polls); the final state. A load starts from a system that has no module of that path.
fn run_op(s: &mut Script, op: u32) -> (u8, i32, u8) {
    let mut j = Job::new();
    if op == LIVE_LOAD {
        s.found = None;
    }
    unsafe {
        assert_eq!(j.queue(s, op, b"mods/a.dkm\0".as_ptr()), OK);
        let mut n = 0;
        while j.phase == 1 && n < 100_000 {
            j.poll(s);
            if let (Some(t), false) = (s.now.as_mut(), s.stalled) {
                *t += 100;
            }
            n += 1;
        }
    }
    s.torn_seen = j.torn;
    (j.phase, j.result, j.step)
}

/// The end state of a reload that failed after the old module was torn down, in the log of the job: the services were told (`finish torn`, which frees the placeholders,
/// writes the gap rows and rebuilds the list), the phase is off, and the job says the module is not loaded (`torn`).
fn assert_not_loaded(s: &Script, what: &str) {
    assert!(
        s.torn_seen,
        "{what}: the job does not say the module is gone"
    );
    assert_eq!(
        s.log.iter().filter(|l| **l == "finish torn").count(),
        1,
        "{what}"
    );
    assert!(
        !s.log.contains(&"finish ok") && !s.log.contains(&"on_loaded"),
        "{what}"
    );
    assert_eq!(s.log.last(), Some(&"phase off"), "{what}");
    assert!(!s.phase_on, "{what}");
}

fn first(s: &Script, name: &str) -> usize {
    s.log
        .iter()
        .position(|l| *l == name)
        .unwrap_or_else(|| panic!("{name} did not run: {:?}", s.log))
}

fn nothing_changed(s: &Script, what: &str) {
    for changed in [
        "begin load",
        "load",
        "quiesce",
        "unload",
        "unloaded",
        "retire",
        "finish ok",
        "finish failed",
        "finish torn",
    ] {
        assert!(
            !s.log.contains(&changed),
            "{what}: {changed} ran: {:?}",
            s.log
        );
    }
    assert!(!s.phase_on && !s.torn_seen, "{what}");
}

fn code(p: &FakePlatform, f: Facts) -> Option<i32> {
    unsafe { refusal(p, &f) }
}
fn all() -> Facts {
    Facts {
        safe_mode: true,
        memory_damaged: true,
        upload_open: true,
        card_busy: true,
        menus: true,
    }
}

mod commands;
mod load;
mod refusals;
mod reload;
mod service;
mod trace;
mod unload;

#[test]
fn a_job_runs_as_its_own_operation_and_leaves_it_at_its_end() {
    let mut s = Script::new();
    unsafe {
        let (mut a, mut b) = (Job::new(), Job::new());
        assert_eq!(a.queue(&mut s, LIVE_RELOAD, b"mods/a.dkm\0".as_ptr()), OK);
        // a second job queued while the first has not run: its number differs, and each poll enters the number of its own job
        assert_eq!(b.queue(&mut s, LIVE_RELOAD, b"mods/b.dkm\0".as_ptr()), OK);
        a.poll(&mut s);
        let in_a = s.op_now;
        b.poll(&mut s);
        let in_b = s.op_now;
        assert_ne!((in_a, in_b), (0, 0));
        assert_ne!(in_a, in_b);
        a.poll(&mut s);
        assert_eq!(s.op_now, in_a);
        let mut n = 0;
        while a.phase == 1 && n < 100_000 {
            a.poll(&mut s);
            if let Some(t) = s.now.as_mut() {
                *t += 100;
            }
            n += 1;
        }
        assert_eq!(a.phase, 2);
        assert_eq!(s.op_now, 0, "the job's end leaves its operation");
    }
}

#[test]
fn services_are_swept_once_at_the_end_of_a_change_and_never_in_a_reload() {
    let mut o = Script::new();
    let mut job = Job::new();
    unsafe {
        for (op, sweeps) in [
            (LIVE_UNLOAD | LIVE_MORE, 0),
            (LIVE_RELOAD, 0),
            (LIVE_UNLOAD, 1),
        ] {
            assert_eq!(job.queue(&mut o, op, b"mods/a.dkm\0".as_ptr()), OK);
            while job.phase == 1 {
                job.poll(&mut o);
            }
            assert_eq!((job.result, o.sweeps), (OK, sweeps), "op {op:#x}");
        }
        // a busy take-down holds the job, and its result stays that of the unload
        o.sweep_busy = 2;
        assert_eq!(job.queue(&mut o, LIVE_UNLOAD, b"mods/a.dkm\0".as_ptr()), OK);
        while job.phase == 1 {
            job.poll(&mut o);
        }
        assert_eq!((job.result, o.sweeps), (OK, 4));
    }
}

/// Run `op` on `o` to the end of the job.
unsafe fn finish_job(job: &mut Job, o: &mut Script, op: u32) {
    assert_eq!(job.queue(o, op, b"mods/a.dkm\0".as_ptr()), OK);
    while job.phase == 1 {
        job.poll(o);
    }
}

#[test]
fn a_job_of_an_apply_that_does_not_end_well_sweeps_as_the_last_one_does() {
    let mut o = Script::new();
    let mut job = Job::new();
    unsafe {
        o.refusal = Some(E_CARD_BUSY);
        finish_job(&mut job, &mut o, LIVE_UNLOAD);
        assert_eq!(
            (job.result, o.sweeps),
            (E_CARD_BUSY, 1),
            "a refused last job"
        );
        finish_job(&mut job, &mut o, LIVE_UNLOAD | LIVE_MORE);
        assert_eq!(o.sweeps, 2, "a refused job ends the apply");
        finish_job(&mut job, &mut o, LIVE_RELOAD);
        assert_eq!(o.sweeps, 2, "a reload is no change of what is needed");
        o.refusal = None;
        o.quiesce_busy = u32::MAX;
        finish_job(&mut job, &mut o, LIVE_UNLOAD | LIVE_MORE);
        assert_eq!(
            (job.result, o.sweeps),
            (E_BUSY, 3),
            "a drain that did not end"
        );
    }
}

#[test]
fn a_job_refused_at_queue_ends_the_apply_and_sweeps() {
    let mut o = Script::new();
    let mut job = Job::new();
    unsafe {
        finish_job(&mut job, &mut o, LIVE_UNLOAD | LIVE_MORE);
        assert_eq!((o.sweeps, job.pending()), (0, false), "more jobs follow");
        // the module of the last job is gone: the queue refuses it, so no job runs
        o.found = None;
        o.sweep_busy = 1;
        let path = b"mods/a.dkm\0".as_ptr();
        assert_eq!(job.queue(&mut o, LIVE_UNLOAD, path), E_NOT_FOUND);
        while job.pending() {
            job.poll(&mut o);
        }
        assert_eq!(o.sweeps, 2, "asked until the busy take-down is done");
        assert_eq!((job.phase, job.result), (2, OK), "the last job stands");
        assert_eq!(job.queue(&mut o, LIVE_UNLOAD, path), E_NOT_FOUND);
        assert!(!job.pending(), "no change is open any more");
    }
}

#[test]
fn nothing_is_swept_once_the_transport_plays() {
    let mut o = Script::new();
    let mut job = Job::new();
    o.plays_at_end = true;
    o.sweep_busy = u32::MAX;
    unsafe { finish_job(&mut job, &mut o, LIVE_UNLOAD) };
    assert_eq!((job.result, o.sweeps), (OK, 0));
}

#[test]
fn a_load_is_told_when_it_is_queued_and_a_removal_when_the_unload_happened() {
    let mut o = Script::new();
    let mut job = Job::new();
    unsafe {
        let path = b"mods/a.dkm\0".as_ptr();
        assert_eq!(job.queue(&mut o, LIVE_UNLOAD, path), OK);
        assert!(o.told.is_empty(), "nothing has happened yet");
        while job.phase == 1 {
            job.poll(&mut o);
        }
        // an unload that is refused later removes nothing
        o.refusal = Some(E_RELOAD_PLAYING);
        finish_job(&mut job, &mut o, LIVE_UNLOAD);
        o.refusal = None;
        o.found = None;
        assert_eq!(job.queue(&mut o, LIVE_LOAD, path), OK);
    }
    let a = b"mods/a.dkm".to_vec();
    assert_eq!(o.told, [(true, a.clone()), (false, a)]);
}

/// A service waits while the runtime changes modules: a live job that runs, and the gap after a job of several.
#[test]
fn a_live_change_is_a_pending_module_change_until_it_is_over() {
    let mut o = Script::new();
    let pending = || unsafe { crate::package::settings_reload::module_changes_pending() };
    unsafe {
        let job = super::real::job();
        *job = Job::new();
        assert!(!pending());
        assert_eq!(
            job.queue(&mut o, LIVE_UNLOAD | LIVE_MORE, b"mods/a.dkm\0".as_ptr()),
            OK
        );
        assert!(pending(), "a job runs");
        while job.phase == 1 {
            job.poll(&mut o);
        }
        assert!(pending(), "more jobs follow");
        // the next one never comes: the passes of the runtime's poll end the wait
        for _ in 0..Job::wait_passes() {
            super::real::poll();
        }
        assert!(!pending());
        *job = Job::new();
    }
}

/// The real job's two words to the set of removals.
#[test]
fn the_real_job_takes_a_removal_back_at_a_load_and_records_one_at_an_unload() {
    let _lock = crate::test_lock::lock_shared_with_package();
    let kept = || unsafe { &*crate::package::removed_modules::KEPT.get().get() };
    let mut real = super::real::RealOps;
    unsafe {
        crate::package::removed_modules::open_for(1);
        real.removed(b"modules/a.dkm");
        assert!(kept().holds(b"a.dkm"));
        real.queued_load(b"modules/a.dkm");
        assert!(!kept().holds(b"a.dkm"));
        crate::package::removed_modules::open_for(0);
    }
}
