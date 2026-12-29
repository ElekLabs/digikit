use super::codes::code_of;
use super::pending_watch::PendingWatch;
use super::reload_state::ReloadState;
use super::session::Handle;
use super::RtTrace;
use super::{RtInstallers, RtLinker, RtManifest, RtPackageCode, RtPackageMemory, Session};
use crate::package::admission::Admission;
use crate::package::dsp;
use crate::package::handlers::ServiceTable;
use crate::package::loader::{Images, Loader, PhaseKind, ProcessorEvent, Registry};
use crate::package::reload::Change;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkrt_abi::boot_path::path_hash;
use dkrt_abi::boot_paths::BootPaths;
use dkrt_abi::package::PackageId;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::plan::{Reason, Verdict};
use dkrt_abi::state::{path_leaf, BootRow, BootRows};
use dkrt_abi::{PROVIDER_BASE, REC_CEIL};
use dkrt_fit::ledger::Owner;
use dkrt_lifecycle::{
    LifecycleError, OperationReport, PackageManager, Phase, Refusal, Step, Trace, TracedSeam,
};
use dkrt_sdk::sel::Record;
use dkrt_sdk::*;

/// The UI passes (`PackageManager::step`) a package may wait, for its attach or for one step of its way out: 6000 passes, a minute or more, since a payload that takes
/// over or gives back a DSP range waits for the link. An attach over it is taken down; a way out over it is held for a restart.
const PASS_LIMIT: u32 = 6000;

/// The package manager of the runtime over its seams.
pub type Manager<P, M, R> = PackageManager<
    RtManifest<P, M, R>,
    TracedSeam<RtPackageMemory<P, M, R>, RtTrace<P, M, R>>,
    TracedSeam<RtLinker<P, M, R>, RtTrace<P, M, R>>,
    TracedSeam<RtInstallers<P, M, R>, RtTrace<P, M, R>>,
    TracedSeam<RtPackageCode<P, M, R>, RtTrace<P, M, R>>,
>;

/// The runtime's package lifecycle: the session the seams share and the manager over them. It lives for the whole run: the boot brings the selection up through it, the live job loads,
/// unloads and reloads modules through it, and the DSP loader reports a failed DSP part to it. It must not move once `init` has run (the seams point into the session).
pub struct Rt<P: PackagePlatform, M: Images, R: Registry> {
    pub(super) session: Session<P, M, R>,
    /// Written in place by `init`; valid while `up`.
    manager: MaybeUninit<Manager<P, M, R>>,
    up: bool,
    /// The take-down of a DSP part that has not finished: the DSP load stays pending until `PackageManager::step` says how it ended.
    dsp_down: Option<DspWait>,
    /// Where the reload of a service stands (`Rt::reload_closure`): whether the live job must ask again (`dsp_step` then leaves the manager's pending take-down to it) and whether a
    /// member went down.
    pub(super) reload: ReloadState,
    /// Why the manager's `step` could not bring a waiting reload's closure back, for the job's next call.
    pub(super) reload_fault: Option<LifecycleError>,
    /// What the log last said about the pending take-down that `PackageManager::step` retries every pass.
    watch: PendingWatch,
}

/// The boot report's rows (`report_boot`): 60 bytes each, 3.8 KB at the ceiling, which the boot task's stack does not carry. The one boot fills it once; `keep_rows` hands the
/// rows to the modules' entries.
static mut REPORT_ROWS: BootRows = BootRows::new();

/// A DSP part's take-down that waits (`Rt::take_down_dsp`): the record, its boot index, the failure code, and whether the load in flight (`in_flight`) or a queued
/// one (`!in_flight`) is the one taken down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DspWait {
    in_flight: bool,
    rec: usize,
    idx: u32,
    code: i32,
}

/// How a take-down of a DSP part ended: `Done` with whether every record's memory is back, or `Busy` (the manager keeps the rest pending and its `step` finishes it).
enum Down {
    Done(bool),
    Busy,
}

impl<P: PackagePlatform, M: Images, R: Registry> Rt<P, M, R> {
    /// The lifecycle over `loader` at `out`, with no manager yet, written in place: `Rt` is 8.8 KB and the boot's stack is shared with the firmware, so it is never built on the
    /// stack and moved.
    ///
    /// # Safety
    /// `out` is valid for writes of an `Rt` and stays where it is (the seams point into it).
    pub unsafe fn init_at(out: *mut Self, loader: *mut Loader<P, M, R>) {
        Session::init(addr_of_mut!((*out).session), loader);
        addr_of_mut!((*out).up).write(false);
        addr_of_mut!((*out).dsp_down).write(None);
        addr_of_mut!((*out).reload).write(ReloadState::Idle);
        addr_of_mut!((*out).reload_fault).write(None);
        addr_of_mut!((*out).watch).write(PendingWatch::new());
    }

    /// The lifecycle over `loader`, by value (host tests; nothing is started yet, so it may move until `boot`).
    #[cfg(test)]
    pub fn new(loader: *mut Loader<P, M, R>) -> Self {
        let mut at = MaybeUninit::<Self>::uninit();
        unsafe {
            Self::init_at(at.as_mut_ptr(), loader);
            at.assume_init()
        }
    }

    /// Build the manager over the loader's kept tables, in its place in `self`: the module at each selection index (`paths`, its store path) and the providers of the search. Call
    /// it once, when `self` is in its place for good.
    ///
    /// # Safety
    /// The loader outlives `self`, its tables do not change under the manifest's views except through `Rt`, and the paths stay valid while their module is up.
    pub unsafe fn init(
        &mut self,
        paths: &[Option<*const u8>; REC_CEIL],
        modules: usize,
    ) -> Result<(), LifecycleError> {
        for (k, p) in paths.iter().enumerate() {
            self.session.modules[k] = p.unwrap_or(core::ptr::null());
        }
        let manifest = RtManifest::of(&mut self.session, modules);
        let (placer, linker, installers, host) = super::traced_seams(&mut self.session);
        self.up = false;
        PackageManager::init(
            self.manager.as_mut_ptr(),
            manifest,
            placer,
            linker,
            installers,
            host,
            PASS_LIMIT,
        )?;
        self.up = true;
        Ok(())
    }

    /// The manager, as a reference that is not tied to a borrow of `self` (like `loader`): one call at a time on one task.
    pub(super) unsafe fn mgr<'a>(&self) -> Option<&'a mut Manager<P, M, R>> {
        if self.up {
            Some(&mut *(self.manager.as_ptr() as *mut Manager<P, M, R>))
        } else {
            None
        }
    }

    pub fn manager(&mut self) -> Option<&mut Manager<P, M, R>> {
        unsafe { self.mgr() }
    }

    pub fn session(&self) -> &Session<P, M, R> {
        &self.session
    }

    /// The loader. Not tied to a borrow of `self`: the manager and the session reach it through their own pointers, one call at a time on one task.
    pub(super) unsafe fn loader<'a>(&self) -> &'a mut Loader<P, M, R> {
        &mut *self.session.loader
    }

    /// The boot's load: every module of the selection is a root of `PackageManager::boot`. The manager orders the services and modules by the package graph, asks the rules of
    /// the core about each package (`Session::admit`), brings the services they need up first, then each module; a package it refuses is reported with the code the loader gave before
    /// (`code_of`), and the rest goes on. The boot record, the log and the module states are written as the boot's load loop wrote them: the providers (log only), then every module
    /// in selection order.
    ///
    /// # Safety
    /// As for `init`; the boot hook's task, once per boot, after `read_tables` and `loader::find_providers`.
    #[inline(never)]
    pub unsafe fn boot(&mut self, selection: &BootPaths) {
        let count = selection.count().min(BOOT_ROWS);
        let mut paths = [None; REC_CEIL];
        for k in 0..count.min(REC_CEIL) {
            paths[k] = selection.path(k);
        }
        let op = self.next_op();
        self.enter_op(op);
        let init = self.init(&paths, count);
        self.session.begin_boot(count);
        let mut roots = [PackageId(0); dkrt_abi::REC_MAX];
        let mut n = 0;
        for k in 0..count.min(REC_CEIL) {
            roots[n] = PackageId(k as u8);
            n += 1;
        }
        let l = self.loader();
        // a provider whose table the shared parser does not accept is in no graph edge, so nothing would ask for it: it is tried as a root, so that its file is refused with the
        // loader's own code and logged, as the boot always did
        for j in 0..l.provider_count() {
            let id = PackageId((PROVIDER_BASE + j) as u8);
            if !l
                .package_table(id)
                .is_some_and(|t| dkheader::PackageHeader::parse(t).is_ok())
            {
                roots[n] = id;
                n += 1;
            }
        }
        l.set_phase(PhaseKind::Boot);
        let report = match (init, self.mgr()) {
            (Ok(()), Some(m)) => m.boot(&roots[..n]),
            (Err(e), _) => Err(e),
            (Ok(()), None) => Err(LifecycleError::NotLive {
                package: PackageId(0),
            }),
        };
        l.set_phase(PhaseKind::Closed);
        // a boot that did not get as far as its first module still numbers the keys of the modules (none stay)
        if !self.session.numbered {
            match self.mgr() {
                Some(m) => self.session.number_keys(m.graph(), m.live()),
                None => {
                    self.session.numbered = true;
                    l.number_boot_keys(&[false; BOOT_ROWS], count);
                }
            }
        }
        let rows = self.report_boot(selection, report);
        self.keep_rows(selection, rows);
        crate::package::boot_idx::set(u32::MAX);
        self.leave_op();
    }

    /// Number a new operation (a boot or a live job): its events carry the number once it is entered.
    pub unsafe fn next_op(&mut self) -> u32 {
        self.loader().next_op()
    }

    /// Operation `op` runs now: the events of the manager's seams and of the installer's gate carry its number until `leave_op`.
    pub unsafe fn enter_op(&mut self, op: u32) {
        self.loader().enter_op(op);
    }

    /// The running operation ended.
    pub unsafe fn leave_op(&mut self) {
        self.loader().leave_op();
    }

    /// The name hash of the service package `service` provides (0 when it provides none).
    unsafe fn provided_name(&self, service: PackageId) -> u32 {
        self.mgr()
            .and_then(|m| m.graph().node(service).and_then(|n| n.provides()))
            .map_or(0, |a| a.name())
    }

    /// The verdict the module states show for the package `id` the manager refused for `why`.
    unsafe fn verdict_of(&mut self, id: PackageId, why: &LifecycleError) -> Verdict {
        let service = if let LifecycleError::NeedRefused { service, .. } = *why {
            service
        } else {
            id
        };
        let service = self.provided_name(service);
        let absent = self.absent_service(id, why);
        verdict_of(
            why,
            self.session.reason(id),
            service,
            |p| self.provided_name(p),
            absent,
        )
    }

    /// The whole name hash of the service that `id` claims and nobody provides, when `why` is that shortage (`Owner::Absent` keeps only its low byte, which stands for it
    /// when no claim of the file says more).
    unsafe fn absent_service(&mut self, id: PackageId, why: &LifecycleError) -> u32 {
        let LifecycleError::Short { short, .. } = *why else {
            return 0;
        };
        let (Owner::Absent(low), pool) = (short.pool().owner(), short.pool().name()) else {
            return 0;
        };
        self.loader()
            .package_table(id)
            .and_then(|t| dkheader::PackageHeader::parse(t).ok())
            .and_then(|h| {
                h.claims()
                    .find(|c| c.resource == pool && c.owner as u8 == low)
            })
            .map_or(low as u32, |c| c.owner)
    }

    /// The log and the counters from what the manager did, and the boot report's rows: one per module of the selection, by selection index, which the modules' records take
    /// afterwards (`keep_rows`). The modules have no records of their own to hold a row until they are loaded, so the loop keeps PLANNED and INIT in these.
    #[inline(never)]
    unsafe fn report_boot(
        &mut self,
        selection: &BootPaths,
        report: Result<OperationReport, LifecycleError>,
    ) -> &'static mut BootRows {
        let rows = &mut *addr_of_mut!(REPORT_ROWS);
        rows.reset();
        let count = selection.count().min(BOOT_ROWS);
        let empty = OperationReport::default();
        let (report, failed) = match &report {
            Ok(r) => (r, None),
            Err(e) => (&empty, Some(*e)),
        };
        let up = |id: PackageId| report.brought_up().as_slice().contains(&id);
        // a package whose DSP part or attach is not over is LOADING: the end of either is reported later (`dsp_step`)
        let dsp_part = |id: PackageId| {
            report.dsp_pending().as_slice().contains(&id)
                || report.attaching().as_slice().contains(&id)
        };
        let refusal = |id: PackageId| {
            report
                .refused()
                .iter()
                .find(|r| r.package == id)
                .map(|r| r.reason)
        };
        let l = self.loader();
        // the providers: log only, in the order the manager tried them (a provider nothing needed was never tried)
        let tried = report
            .brought_up()
            .as_slice()
            .iter()
            .copied()
            .chain(report.refused().iter().map(|r| r.package));
        for id in tried {
            let Some(j) = (id.0 as usize).checked_sub(PROVIDER_BASE) else {
                continue;
            };
            let res = if let Some(why) = refusal(id) {
                code_of(&why)
            } else if dsp_part(id) {
                LOADING
            } else {
                OK
            };
            let o = self.session.provider_outcome(id);
            let ok = res == OK || res == LOADING;
            if !ok {
                // refused at the boot: the live check must not count on it (a provider only taken down since is another matter)
                l.mark_provider_unusable(j);
            }
            let (hash, base) = if res == E_DECL_KIND && o.decl_diff.0 != 0 {
                (o.decl_diff.1, o.decl_diff.0)
            } else if res == E_IMPORT && o.import_hash != 0 {
                (o.import_hash, 0)
            } else if let Some(LifecycleError::NeedRefused { service, .. }) = refusal(id) {
                // refused because a need failed: the line names that need (the root cause), not the service's own hash
                (self.provided_name(service), 0)
            } else {
                (
                    l.provided_hash(j),
                    if ok {
                        crate::package::records::module(id.0 as usize).base
                    } else {
                        0
                    },
                )
            };
            crate::package::resident::boot::report_provider(l.provider_file(j), res, hash, base);
        }
        // the modules: the verdict of the graph and the rules of the core, then the load, in selection order
        let mut verdicts = [Verdict::Accepted; BOOT_ROWS];
        for k in 0..count {
            if let Some(why) = refusal(PackageId(k as u8)) {
                verdicts[k] = self.verdict_of(PackageId(k as u8), &why);
            }
            if let Some(row) = rows.row_mut(k) {
                row.set_boot_path(path_hash(selection.path(k).unwrap_or(core::ptr::null())));
            }
            rows.planned(k, verdicts[k]);
        }
        for k in 0..count {
            let id = PackageId(k as u8);
            let res = if let Verdict::Refused(why) = verdicts[k] {
                why.code()
            } else {
                rows.init(k);
                let res = if let Some(e) = failed {
                    code_of(&e)
                } else if up(id) {
                    if dsp_part(id) {
                        LOADING
                    } else {
                        OK
                    }
                } else if let Some(why) = refusal(id) {
                    code_of(&why)
                } else {
                    E_NOT_FOUND
                };
                rows.finished(k, res);
                res
            };
            let missing = if res == E_IMPORT {
                self.session.missing_of(k)
            } else {
                [0u8; NEEDS_LEN]
            };
            if let Some(row) = rows.row_mut(k) {
                row.set_result(res);
                if res == E_IMPORT && missing[0] != 0 {
                    row.set_needs(&missing);
                }
                row.set_name(path_leaf(selection.path(k).unwrap_or(core::ptr::null())));
            }
            crate::package::resident::boot::report_module(
                k,
                selection.path(k).unwrap_or(core::ptr::null()),
                res,
                &missing,
                &l.captured_name(k),
            );
        }
        rows
    }

    /// The pass after the boot's report: each module of the selection gets its row in its record (`Loader::keep_row`): a loaded module's own, the image-less record of one that
    /// did not load. Done once the loop is over, so the small blocks do not sit between the modules' own in the arena. A module the arena has no room for here shows FAILED with
    /// `E_NOMEM` (`LoadsView`) and keeps its own load status in the log only, with a lifecycle event of its place step.
    unsafe fn keep_rows(&mut self, selection: &BootPaths, rows: &BootRows) {
        let count = selection.count().min(BOOT_ROWS).min(REC_CEIL);
        for k in 0..count {
            let Some(row) = rows.row(k) else {
                continue;
            };
            if self.loader().keep_row(k, row) != OK {
                let op = self.loader().op();
                super::trace::emit(
                    op,
                    dkrt_lifecycle::Phase::End,
                    dkrt_lifecycle::Step::Place,
                    PackageId(k as u8),
                    super::trace::stem_hash(selection.path(k).unwrap_or(core::ptr::null())),
                    E_NOMEM,
                    0,
                );
            }
        }
    }

    /// Whether the module at record `rec` may be taken down now: the refusals of its services (`can_stop` for it) and of the services that need it. `None` when nothing refuses.
    pub unsafe fn refusal(&mut self, rec: usize) -> Option<i32> {
        if self.loader().processor_retained(rec) {
            return Some(E_RELOAD_RETAINED);
        }
        let m = self.mgr()?;
        match m.check_stop(PackageId(rec as u8)) {
            Ok(()) => None,
            Err(LifecycleError::NotLive { .. }) => None,
            Err(e) => Some(code_of(&e)),
        }
    }

    /// Take module record `rec` down for the live job, called each pass until it is over: its live consumers and the module itself, no service
    /// (`take_down_closure`). The DSP side is asked first, while the module is whole, so that the job can give its tick back; once the manager has started
    /// (`Change::Waiting`) the module is leaving and is never given back.
    pub unsafe fn unload(&mut self, rec: usize) -> Change {
        let id = PackageId(rec as u8);
        let Some(m) = self.mgr() else {
            return Change::Unchanged(E_NOT_FOUND);
        };
        if m.restart_needed(id) {
            return Change::Over(E_RELOAD_RETAINED);
        }
        if !m.live().contains(id) {
            return Change::Over(OK);
        }
        if m.is_leaving(id) {
            return Change::Waiting;
        }
        // the manager's own refusal comes before a DSP row is cleared
        if m.restore_pending().is_some() {
            return Change::Unchanged(E_BUSY);
        }
        if !self
            .session
            .loader
            .as_mut()
            .is_some_and(|l| l.package_dsp_ready(id))
        {
            return Change::Unchanged(E_BUSY);
        }
        match m.take_down_closure(id) {
            // the consumers that went with the module are no longer active in the boot record (the job marks the module itself)
            Ok(report) => {
                self.settle_down(id, &report);
                Change::Over(OK)
            }
            Err(LifecycleError::Busy { .. }) => Change::Waiting,
            Err(e) => Change::Unchanged(code_of(&e)),
        }
    }

    /// The end of a live change: take down the services that nothing needs and that may leave (`PackageManager::take_down_unneeded`). `OK`, or `E_BUSY` while the job asks
    /// again: a service that would leave has work of its own in flight, or a service is still leaving (a file or I/O step of it still runs).
    pub unsafe fn sweep(&mut self) -> i32 {
        let Some(m) = self.mgr() else {
            return OK;
        };
        if m.restore_pending().is_some() {
            return E_BUSY;
        }
        let (order, busy) = m.unneeded();
        for &p in order.as_slice() {
            if !self.loader().package_dsp_ready(p) {
                return E_BUSY;
            }
        }
        // any other failure leaves the service up: the job asks no code
        let leaving = matches!(
            m.take_down_unneeded(order),
            Err(LifecycleError::Busy { .. })
        );
        if busy || leaving {
            E_BUSY
        } else {
            OK
        }
    }

    /// A live job timed out after sending an irreversible retirement request.
    /// Continue the teardown while the device waits for the peer to acknowledge.
    pub unsafe fn retain_unload(&mut self, rec: usize) -> bool {
        if !self.loader().retain_processor_retirement(rec) {
            return false;
        }
        let idx = self.loader().sel_index(rec);
        crate::package::resident::boot::report_taken_down(idx as u32, E_RELOAD_RETAINED);
        true
    }

    /// Load the file at `path` into selection index `k` as module record `k` (`Loader::live_prepare`, then `PackageManager::load`). `OK`, `LOADING` (the DSP part follows), or the
    /// refusal in the loader's codes.
    pub unsafe fn live_load(&mut self, k: usize, path: *const u8) -> i32 {
        let r = self.loader().live_prepare(k, path);
        if r != OK {
            return r;
        }
        let r = self.load_prepared(k, path);
        if r != OK && r != LOADING {
            // the acceptance of the index goes and no free record keeps it
            self.loader().retire_index(k);
        }
        r
    }

    /// Load the new file of a reload into record `rec`, which `unload` took down (`Loader::reload_prepare`, then `PackageManager::load`).
    pub unsafe fn reload_load(&mut self, rec: usize, path: *const u8) -> i32 {
        let r = self.loader().reload_prepare(rec, path);
        if r != OK {
            return r;
        }
        self.load_prepared(rec, path)
    }

    unsafe fn load_prepared(&mut self, rec: usize, path: *const u8) -> i32 {
        let id = PackageId(rec as u8);
        self.session.modules[rec] = path;
        self.session.clear_refusal(id);
        let l = self.loader();
        l.clear_failure_detail();
        let Some(m) = self.mgr() else {
            return E_NOT_FOUND;
        };
        // the rules of the core judge the module against the live set: every live module has taken its keys
        self.session.admission = Admission::new();
        l.seed_live(&mut self.session.admission, rec);
        self.session.admitted[rec] = false;
        // the file's table and the needs it names are the ones the graph must hold
        m.manifest_mut().reread(BOOT_ROWS);
        if let Err(e) = m.refresh_graph() {
            return code_of(&e);
        }
        l.set_phase(PhaseKind::Live);
        let out = m.load(id);
        l.set_phase(PhaseKind::Closed);
        match out {
            Ok(report) => {
                if report.dsp_pending().as_slice().contains(&id)
                    || report.attaching().as_slice().contains(&id)
                {
                    LOADING
                } else {
                    OK
                }
            }
            Err(e) => code_of(&e),
        }
    }

    /// The DSP part of record `rec` failed or was given up: its closure goes down through the manager (the queued DSP loads of its consumers are removed first), the modules that
    /// went with it are marked taken down (`E_MISSING`). `Done` says whether every record's memory is back (else the DSP state stays retained); `Busy` when the restore waits for
    /// a task to park: the manager keeps the take-down pending and the caller retries it on a later pass.
    unsafe fn take_down_dsp(&mut self, rec: usize) -> Down {
        let id = PackageId(rec as u8);
        let Some(m) = self.mgr() else {
            return Down::Done(false);
        };
        let order = m.graph().reload_order(id, m.live());
        for &d in order.as_slice() {
            if d != id {
                dsp::dequeue(d.0 as usize);
            }
        }
        match m.take_down_closure(id) {
            Ok(report) => Down::Done(self.settle_down(id, &report)),
            Err(LifecycleError::NotLive { .. }) => Down::Done(true),
            // past its restore nothing of it can be given back to the DSP loader in this pass: the failure ends now with the memory not reclaimed, and the manager goes on
            Err(LifecycleError::Busy { .. }) if past_restore(m, id) => Down::Done(false),
            // `RestorePending`: an earlier take-down (a queued load given up) still waits: this one waits with it
            Err(LifecycleError::Busy { .. } | LifecycleError::RestorePending { .. }) => Down::Busy,
            Err(_) => Down::Done(false),
        }
    }

    /// The modules `report` took down are marked taken down (`E_MISSING`) in the boot record, but not `id` and not one the report refused (those get their own
    /// code); whether every one's memory is back (none needs a restart). Each has finished its stop, so none holds a processor any more.
    unsafe fn settle_down(&mut self, id: PackageId, report: &OperationReport) -> bool {
        for &d in report.taken_down().as_slice() {
            let own_code = d == id || report.refused().iter().any(|r| r.package == d);
            if !own_code && (d.0 as usize) < PROVIDER_BASE {
                if let Some(idx) = self.boot_index(d) {
                    crate::package::resident::boot::report_taken_down(idx, E_MISSING);
                }
            }
        }
        report.restart_needed().is_empty()
    }

    /// One UI pass of what waits in the manager (`PackageManager::step`): the only driver of a package that leaves and of an attach that answered `Pending`. The
    /// retries of a take-down log nothing themselves (a quiet operation: the seams and the gate log nothing), except while a reload waits: a note says when the wait
    /// starts or changes and when it ends. The end of each is reported to the boot record the way the end of a DSP part is: a module that was LOADING is ACTIVE or
    /// FAILED with the code of the refusal, the modules that went down with a failed package are marked taken down, and one that needs a restart says so.
    unsafe fn step_packages(&mut self) {
        let Some(m) = self.mgr() else {
            return;
        };
        let leaving = m.restore_pending();
        // a take-down that ended outside `step` leaves no stale wait behind
        self.watch.follow(leaving);
        let l = self.loader();
        // the asks of a held package are quiet too: nothing but them runs when nothing leaves and nothing attaches
        let quiet = (leaving.is_some() || !m.is_attaching()) && !self.reload.is_waiting();
        let name = match leaving {
            Some(p) if quiet => {
                Trace::name_of(&RtTrace::new(Handle(&mut self.session as *mut _)), p)
            }
            _ => 0,
        };
        let op = l.op();
        if quiet {
            l.enter_quiet();
        }
        let report = m.step();
        if quiet {
            l.leave_quiet();
        }
        let Some(report) = report else {
            return;
        };
        if let Some(package) = leaving.filter(|_| quiet) {
            self.note_wait(op, package, name, &report);
        }
        for &p in report.brought_up().as_slice() {
            if let Some(idx) = self.boot_index(p) {
                crate::package::resident::boot::report_dsp(idx, OK);
            }
        }
        // a package that is gone: its row takes the end it parked while it was leaving (`end_row`), or loses the RESTART NEEDED of one that was held (not while the
        // DSP is retained: it could not be loaded again)
        for &p in report.taken_down().as_slice() {
            if report.restart_needed().as_slice().contains(&p) {
                continue;
            }
            if let Some((idx, row)) = self.boot_index(p).and_then(|i| Some((i, row_of(i)?))) {
                if row.state() == STATE_DSP_LOADING && row.result() < OK {
                    crate::package::resident::boot::report_dsp(idx, row.result());
                } else if !dsp::retained() {
                    row.released();
                }
            }
        }
        if let Some(first) = report.refused().first() {
            self.settle_down(first.package, &report);
        }
        for r in report.refused() {
            self.report_failed(r.package, code_of(&r.reason));
        }
        for &p in report.restart_needed().as_slice() {
            // a module that is up shows it too, not only one whose load was not over
            if let Some(idx) = self.boot_index(p) {
                crate::package::resident::boot::report_taken_down(idx, E_RELOAD_RETAINED);
                // a row that had failed before the package was held says it too
                if let Some(row) = row_of(idx) {
                    row.held();
                }
            } else {
                self.report_failed(p, E_RELOAD_RETAINED);
            }
        }
        if self.reload.is_waiting() && leaving.is_some() {
            self.reload_fault = self
                .reload_fault
                .or_else(|| report.refused().first().map(|r| r.reason));
        }
        if let Some(w) = self.dsp_down {
            let id = PackageId(w.rec as u8);
            if past_restore(m, id) {
                self.dsp_down = None;
                self.end_down(w);
            } else if m.restore_pending().is_none() {
                // the take-down it waited for is over, or left this record out: ask for it
                self.settle_down(id, &report);
                self.dsp_down = None;
                self.fail_part(w);
            }
        }
    }

    /// Does the manager take a package down by itself, with or without a job that asked? A held package is not waited for.
    pub unsafe fn taking_down(&self) -> bool {
        self.mgr().is_some_and(|m| m.restore_pending().is_some())
    }

    /// The log's note about the wait of `package`, after a quiet pass.
    unsafe fn note_wait(
        &mut self,
        op: u32,
        package: PackageId,
        name: u32,
        report: &OperationReport,
    ) {
        let (status, task) = if report.restart_needed().as_slice().contains(&package) {
            (E_RELOAD_RETAINED, None)
        } else if report.pending() == Some(package) {
            (E_BUSY, report.pending_task())
        } else {
            (OK, None)
        };
        let Some(note) = self.watch.observe(package, status, task) else {
            return;
        };
        if super::trace_on() {
            let step = if note.waiting() {
                Step::ParkWait
            } else {
                Step::Restore
            };
            super::trace_emit(op, Phase::Note, step, package, name, note.status, note.task);
        }
    }

    /// The DSP part or the attach of package `p` (boot index `idx`) ended with `code`. A package that is still leaving is not done: its row stays DSP_LOADING and only
    /// keeps the code, and `step_packages` ends it when the package is gone, or says RESTART NEEDED when it is held.
    unsafe fn end_row(&mut self, p: PackageId, idx: u32, code: i32) {
        let leaving = self
            .mgr()
            .is_some_and(|m| m.is_leaving(p) && !m.restart_needed(p));
        match row_of(idx) {
            Some(row) if leaving && row.state() == STATE_DSP_LOADING => row.set_result(code),
            _ => crate::package::resident::boot::report_dsp(idx, code),
        }
    }

    /// The boot record's account of package `p` that failed or needs a restart, with `code`.
    unsafe fn report_failed(&mut self, p: PackageId, code: i32) {
        if let Some(idx) = self.boot_index(p) {
            self.end_row(p, idx, code);
        } else if let Some(j) = (p.0 as usize).checked_sub(PROVIDER_BASE) {
            let l = self.loader();
            crate::package::resident::boot::report_provider(
                l.provider_file(j),
                code,
                l.provided_hash(j),
                0,
            );
        }
    }

    /// The selection index of package `p` when it is a module that has one (the boot record's index).
    unsafe fn boot_index(&self, p: PackageId) -> Option<u32> {
        if (p.0 as usize) >= PROVIDER_BASE {
            return None;
        }
        let k = self
            .session
            .loader
            .as_ref()
            .map_or(u8::MAX, |l| l.sel_index(p.0 as usize));
        (k != u8::MAX).then_some(k as u32)
    }

    /// Take down the package of a DSP part that failed or was given up, then end the part (`end_down`). A take-down that waits keeps the part pending, and
    /// `step_packages` ends it here.
    #[inline(never)]
    unsafe fn fail_part(&mut self, d: DspWait) {
        match self.take_down_dsp(d.rec) {
            Down::Done(_) => self.end_down(d),
            Down::Busy => self.dsp_down = Some(d),
        }
    }

    /// The end of a DSP part's take-down: the boot record gets the code and the DSP loader goes on. It stays retained only when the DSP cannot be used
    /// (`dsp::usable`); a package that did not leave keeps its own range either way.
    #[inline(never)]
    unsafe fn end_down(&mut self, d: DspWait) {
        let usable = dsp::usable(d.rec, d.in_flight);
        if usable {
            self.end_row(PackageId(d.rec as u8), d.idx, d.code);
        } else {
            // the retained DSP ends the load here: nothing can finish it, and the row says RESTART NEEDED when the package is held
            crate::package::resident::boot::report_dsp(d.idx, d.code);
        }
        if d.in_flight {
            dsp::fail_done(usable, d.code);
        } else if !usable {
            dsp::ds().phase = dsp::PH_RETAINED;
        }
    }

    /// Give up the DSP part of module record `rec`: the transfer in flight is taken down and the queue goes on, or the queued load is removed, exactly as when the DSP loader itself
    /// fails. A restore that waits for a task to park keeps the load pending: a later pass finishes it. `false` when `rec` has neither a load in flight nor one queued (its DSP part
    /// has ended: the caller reads the result).
    pub unsafe fn cancel_dsp(&mut self, rec: usize, code: i32) -> bool {
        if self.loader().cancel_processor(rec) {
            let _ = self.loader().reload_quiesce(rec);
            let idx = self.loader().sel_index(rec);
            crate::package::resident::boot::report_dsp(idx as u32, code);
            return true;
        }
        let d = dsp::ds();
        let in_flight = d.phase != dsp::PH_IDLE && d.pending.rec as usize == rec;
        if in_flight || dsp::dequeue(rec) {
            let idx = if in_flight {
                d.pending.boot_idx
            } else {
                self.session
                    .loader
                    .as_ref()
                    .map_or(u8::MAX, |l| l.sel_index(rec)) as u32
            };
            self.fail_part(DspWait {
                in_flight,
                rec,
                idx,
                code,
            });
            true
        } else if let Some(m) = self
            .mgr()
            .filter(|m| m.state_of(PackageId(rec as u8)) == Some(dkrt_lifecycle::State::Attaching))
        {
            // not a DSP load: an attach that stays pending (a payload) is given up the same way
            let id = PackageId(rec as u8);
            // a take-down already pending (or any refusal) leaves the attach as it was: the cancel is not done, the caller asks again
            let Ok(report) = m.cancel_attach(
                id,
                LifecycleError::Failed {
                    package: id,
                    entering: dkrt_lifecycle::State::Active,
                    status: code,
                },
            ) else {
                return false;
            };
            self.settle_down(id, &report);
            if let Some(idx) = self.boot_index(id) {
                self.end_row(id, idx, code);
            }
            true
        } else {
            false
        }
    }

    /// One UI-loop pass of the DSP loader. What waits in the manager goes on first (`step_packages`): when a take-down of a DSP part ends the failure is settled, and
    /// while a failed load in flight waits for it the loader does not step. One the manager holds for a restart leaves the DSP state retained. A DSP part that failed
    /// takes its package's closure down through the manager (`take_down_dsp`) before the loader tells the boot record and starts the next load.
    pub unsafe fn dsp_step(&mut self, l: ServiceTable) {
        // the reader clock counts this pass, then the tables free the rows that are idle: before the manager's step, so a take-down that waits for them can end in it
        if let Some(t) = crate::package::tables::get() {
            t.clock().pass();
            t.sweep();
        }
        self.step_packages();
        match self.loader().advance_processor(l) {
            Some(ProcessorEvent::Finished(rec, result)) => {
                if result != OK {
                    let _ = self.loader().reload_quiesce(rec);
                }
                let idx = self.loader().sel_index(rec);
                crate::package::resident::boot::report_dsp(idx as u32, result);
            }
            // during a reload the job stays in `Reclaiming` and `advance_processor` emits `Retired` again on a later pass
            Some(ProcessorEvent::Retired(_)) if self.reload.is_waiting() => {}
            Some(ProcessorEvent::Retired(rec)) => {
                let id = PackageId(rec as u8);
                let quiesced = self.loader().reload_quiesce(rec);
                // a take-down that waits for a task to park (`Down::Busy`) keeps the job in `Reclaiming`: the event comes again on a later pass
                if matches!(quiesced, OK | E_NOT_FOUND)
                    && !crate::package::records::menus_held(rec)
                    && self.loader().package_dsp_ready(id)
                    && matches!(self.take_down_dsp(rec), Down::Done(true))
                {
                    self.loader().processor_reclaimed(rec);
                }
            }
            None => {}
        }
        if self.dsp_down.is_some_and(|w| w.in_flight) {
            return;
        }
        match self.loader().dsp_advance(l) {
            dsp::Advance::Pending => {}
            dsp::Advance::Failed(code) => {
                let p = &dsp::ds().pending;
                self.fail_part(DspWait {
                    in_flight: true,
                    rec: p.rec as usize,
                    idx: p.boot_idx,
                    code,
                });
            }
            dsp::Advance::Loaded => self.loader().dsp_loaded(l),
        }
    }
}

/// The boot record's row of selection index `idx`.
unsafe fn row_of(idx: u32) -> Option<&'static mut BootRow> {
    crate::package::records::index()
        .get(idx as usize)
        .map(|r| r.entry_mut().row_mut())
}

/// The verdict the module states show for a package the manager refused for `why`: the planner's reasons for a refusal that is the graph's or the rules of the core's, none for a
/// failure of a step (its code is its result). `admission` is why the rules of the core refused the package, `service` the name hash of the service a need refused, `named` the name hash of
/// the service a package provides (0: none): the service of a `Short` is the owner of a service pool, or the holder of a platform pool. `claimed` is the whole name hash
/// of the absent service a `Short` names (0 otherwise).
pub(crate) fn verdict_of(
    why: &LifecycleError,
    admission: Option<Reason>,
    service: u32,
    named: impl Fn(PackageId) -> u32,
    absent: u32,
) -> Verdict {
    // if-let chains, not a `match`: a dense match becomes a PC-relative jump table, which is not ColdFire code
    if let LifecycleError::Graph(Refusal::Unmet { service, .. }) = *why {
        Verdict::Refused(Reason::NeedMissing(service))
    } else if let LifecycleError::Graph(Refusal::Incompatible { .. }) = *why {
        Verdict::Refused(Reason::NeedVersion)
    } else if let LifecycleError::Graph(Refusal::Cycle { .. }) = *why {
        Verdict::Refused(Reason::NeedMissing(0))
    } else if let LifecycleError::Graph(Refusal::DuplicateService { service, .. }) = *why {
        // the name is held by the first provider: the one place of `core.services`
        Verdict::Refused(Reason::Short(service, dkrt_abi::plan::POOL_SERVICES))
    } else if let LifecycleError::Short { short, .. } = *why {
        let pool = short.pool();
        if let Owner::Absent(_) = pool.owner() {
            return Verdict::Refused(Reason::NoPool(absent, pool.name()));
        }
        let holder = if let Owner::Package(o) = pool.owner() {
            Some(o)
        } else {
            short.holder()
        };
        let service = holder.map_or(dkheader::name_hash("core"), |o| named(PackageId(o.0)));
        Verdict::Refused(Reason::Short(service, pool.name()))
    } else if let LifecycleError::Admission { .. } = *why {
        admission.map_or(Verdict::Accepted, Verdict::Refused)
    } else if let LifecycleError::NeedRefused { .. } = *why {
        Verdict::Refused(Reason::NeedMissing(service))
    } else {
        Verdict::Accepted
    }
}

/// The lifecycle of the device.
mod device {
    use super::*;
    use crate::package::loader::{DeviceImages, RealRegistry};
    use crate::package::resident::platform::TablePlatform;
    use core::mem::MaybeUninit;
    use core::ptr::addr_of_mut;

    pub type Real = Rt<TablePlatform, DeviceImages, RealRegistry>;

    /// Zero bytes until the boot starts it (a `MaybeUninit`, so the static stays out of `.data`).
    static mut RT: MaybeUninit<Real> = MaybeUninit::uninit();
    static mut UP: bool = false;

    pub fn get() -> Option<&'static mut Real> {
        unsafe {
            if *addr_of_mut!(UP) {
                Some(&mut *(*addr_of_mut!(RT)).as_mut_ptr())
            } else {
                None
            }
        }
    }

    /// Start the lifecycle in its place, over `loader`.
    pub unsafe fn start(loader: *mut crate::package::loader::Real) {
        Rt::init_at((*addr_of_mut!(RT)).as_mut_ptr(), loader);
        *addr_of_mut!(UP) = true;
    }

    /// Start the lifecycle in its place and run the boot's load (once per boot).
    pub unsafe fn boot(selection: &BootPaths) {
        // the platform tables of the image (its descriptors) are bound before the first service starts; an image without them, or a descriptor that is refused, leaves every table verb at `E_MISSING`
        let _ = crate::package::tables::boot();
        start(crate::package::loader::real());
        if let Some(rt) = get() {
            rt.boot(selection);
        }
    }
}

pub(crate) use device::{boot, get};

/// A host test's lifecycle over the real loader (the static of the cleanup tests): a manager over `modules` module packages from the loader's kept tables, with the modules `active`
/// up as if their bring-up had run.
#[cfg(test)]
pub(crate) unsafe fn test_up(modules: usize, active: &[usize]) {
    device::start(crate::package::loader::real());
    let rt = get().unwrap();
    rt.init(&[None; REC_CEIL], modules).unwrap();
    for &r in active {
        rt.manager().unwrap().assume_active(PackageId(r as u8));
    }
}

/// Whether `id` is on its way out with its entries already back in the firmware: what it still waits for is its stop or its memory.
fn past_restore<P: PackagePlatform, M: Images, R: Registry>(
    m: &Manager<P, M, R>,
    id: PackageId,
) -> bool {
    m.state_of(id) >= Some(dkrt_lifecycle::State::Stopping)
}

/// One UI-loop pass of the DSP loader, through the lifecycle once the boot has started it (a safe boot has no DSP load and starts none).
pub(crate) unsafe fn dsp_step() {
    if let Some(rt) = get() {
        rt.dsp_step(crate::package::handlers::services());
    }
}

#[cfg(test)]
mod tests;
