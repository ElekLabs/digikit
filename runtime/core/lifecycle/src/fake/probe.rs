use crate::PackageId;
use dkrt_abi::provider::Status;
use std::boxed::Box;
use std::cell::RefCell;
use std::rc::Rc;
use std::vec::Vec;

/// One call a seam received. `Attach` and `Detach` carry the consumer; the services of the call are in [`Probe::walk_of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeamCall {
    /// `Manifest::admit`: only for `Probe::fail`; the asks are in [`Probe::admitted`].
    Admit(PackageId),
    /// `PackageCode::services_up`.
    ServicesUp,
    Place(PackageId),
    Link(PackageId),
    Start(PackageId),
    Install(PackageId),
    Activate(PackageId),
    Deactivate(PackageId),
    Attach(PackageId),
    CanStop(PackageId),
    Detach(PackageId),
    Restore(PackageId),
    Stop(PackageId),
    /// `PackageCode::export_state`.
    ExportState(PackageId),
    /// `PackageCode::import_state`.
    ImportState(PackageId),
    StartDsp(PackageId),
    Unbind(PackageId),
    Free(PackageId),
    /// `PackageMemory::retain`: the package's rows are stuck and its memory is kept.
    Retain(PackageId),
}

#[derive(Default)]
struct Inner {
    calls: Vec<SeamCall>,
    faults: Vec<(SeamCall, Status)>,
    busy: Vec<(PackageId, usize)>,
    attach_pending: Vec<(PackageId, usize)>,
    detach_pending: Vec<(PackageId, usize)>,
    quiet_waits: Vec<(PackageId, usize)>,
    stop_pending: Vec<(PackageId, usize)>,
    free_pending: Vec<(PackageId, usize)>,
    stuck: Vec<PackageId>,
    vacated: Vec<PackageId>,
    /// For each vacate, the packages and how many calls were logged before it.
    vacate_marks: Vec<(PackageId, usize)>,
    quiet_asks: Vec<PackageId>,
    /// For each `quiet` that answered other than `Wait`, the package and how many calls were logged before it.
    idle_marks: Vec<(PackageId, usize)>,
    stays: Vec<PackageId>,
    walks: Vec<(PackageId, Vec<PackageId>)>,
    admits: Vec<PackageId>,
    /// The packages whose tick runs: activated and not deactivated.
    ticking: Vec<PackageId>,
    /// (consumer, service, ticks): the detach of the consumer leaves the service this much work.
    work_on_detach: Vec<(PackageId, PackageId, usize)>,
    /// The ticks left of each service's work.
    work: Vec<(PackageId, usize)>,
    attach_work: Vec<(PackageId, Box<dyn FnOnce()>)>,
}

/// The call log and the faults of one fake world. Clones share the same state.
#[derive(Clone, Default)]
pub struct Probe(Rc<RefCell<Inner>>);

impl Probe {
    /// Every call so far, in order.
    pub fn calls(&self) -> Vec<SeamCall> {
        self.0.borrow().calls.clone()
    }

    pub fn clear(&self) {
        let mut i = self.0.borrow_mut();
        i.calls.clear();
        i.admits.clear();
        i.vacated.clear();
        i.vacate_marks.clear();
        i.quiet_asks.clear();
        i.idle_marks.clear();
    }

    /// The packages `Manifest::admit` was asked about, in order. They are not in [`Probe::calls`]: the manifest is not a seam of the steps of a package.
    pub fn admitted(&self) -> Vec<PackageId> {
        self.0.borrow().admits.clone()
    }

    /// Records an `admit` of `package`; the status of a fault set with `fail(SeamCall::Admit(package), ..)`, once.
    pub(super) fn record_admit(&self, package: PackageId) -> Result<(), Status> {
        let mut i = self.0.borrow_mut();
        i.admits.push(package);
        let call = SeamCall::Admit(package);
        match i.faults.iter().position(|(c, _)| *c == call) {
            Some(k) => Err(i.faults.remove(k).1),
            None => Ok(()),
        }
    }

    /// The next call equal to `call` fails with `status` (the call is recorded; a failed `Restore` or `CanStop` keeps the package as it is).
    pub fn fail(&self, call: SeamCall, status: Status) {
        self.0.borrow_mut().faults.push((call, status));
    }

    /// `package` answers that it does not leave (`PackageCode::can_leave`).
    pub fn stays(&self, package: PackageId) {
        self.0.borrow_mut().stays.push(package);
    }

    pub(super) fn stays_up(&self, package: PackageId) -> bool {
        self.0.borrow().stays.contains(&package)
    }

    /// The next `times` restores of `package` answer busy.
    pub fn busy_restore(&self, package: PackageId, times: usize) {
        self.0.borrow_mut().busy.push((package, times));
    }

    /// The next `times` `attach` calls for `package` that would succeed answer `Pending` first (the call is recorded each time).
    pub fn pending_attach(&self, package: PackageId, times: usize) {
        self.0.borrow_mut().attach_pending.push((package, times));
    }

    /// The next `attach` of `package` runs `work` first, as a service's attach calls back into the runtime.
    pub fn during_attach(&self, package: PackageId, work: impl FnOnce() + 'static) {
        self.0
            .borrow_mut()
            .attach_work
            .push((package, Box::new(work)));
    }

    pub(super) fn run_attach_work(&self, package: PackageId) {
        let work = {
            let mut i = self.0.borrow_mut();
            let at = i.attach_work.iter().position(|(p, _)| *p == package);
            at.map(|k| i.attach_work.remove(k).1)
        };
        if let Some(work) = work {
            work();
        }
    }

    /// The next `times` `detach` calls for `package` answer `Pending` (the call is recorded each time).
    pub fn pending_detach(&self, package: PackageId, times: usize) {
        self.0.borrow_mut().detach_pending.push((package, times));
    }

    /// The next `times` `quiet` asks for `package` answer `Wait` (they are in [`Probe::quiet_asks`], not in [`Probe::calls`]).
    pub fn wait_quiet(&self, package: PackageId, times: usize) {
        self.0.borrow_mut().quiet_waits.push((package, times));
    }

    /// The next `times` `stop` calls for `package` answer `Pending` (the call is recorded each time).
    pub fn pending_stop(&self, package: PackageId, times: usize) {
        self.0.borrow_mut().stop_pending.push((package, times));
    }

    /// The next `times` `free` calls for `package` answer `Pending` (the call is recorded each time).
    pub fn pending_free(&self, package: PackageId, times: usize) {
        self.0.borrow_mut().free_pending.push((package, times));
    }

    pub(super) fn take_pending_stop(&self, package: PackageId) -> bool {
        Self::count_down(&mut self.0.borrow_mut().stop_pending, package)
    }

    pub(super) fn take_pending_free(&self, package: PackageId) -> bool {
        Self::count_down(&mut self.0.borrow_mut().free_pending, package)
    }

    /// The next detach of `consumer` leaves `service` with work of its own that ends after `ticks` ticks of the service ([`Probe::tick`]) and by nothing else: it may
    /// not stop before that.
    pub fn work_on_detach(&self, consumer: PackageId, service: PackageId, ticks: usize) {
        self.0
            .borrow_mut()
            .work_on_detach
            .push((consumer, service, ticks));
    }

    /// One UI pass of the ticks: the work of each package whose tick runs goes one step on.
    pub fn tick(&self) {
        let i = &mut *self.0.borrow_mut();
        for (p, left) in &mut i.work {
            if i.ticking.contains(p) {
                *left = left.saturating_sub(1);
            }
        }
    }

    /// Whether the tick of `package` runs.
    pub fn ticks(&self, package: PackageId) -> bool {
        self.0.borrow().ticking.contains(&package)
    }

    pub(super) fn working(&self, package: PackageId) -> bool {
        let i = self.0.borrow();
        i.work.iter().any(|&(p, left)| p == package && left > 0)
    }

    /// `quiet` answers `Stuck` for `package` from now on (after its waits).
    pub fn stick(&self, package: PackageId) {
        self.0.borrow_mut().stuck.push(package);
    }

    /// The packages `PackageCode::vacate` was called for, in order. Not in [`Probe::calls`]: existing call logs stay as they are.
    pub fn vacated(&self) -> Vec<PackageId> {
        self.0.borrow().vacated.clone()
    }

    /// The packages `PackageCode::quiet` was asked about, in order.
    pub fn quiet_asks(&self) -> Vec<PackageId> {
        self.0.borrow().quiet_asks.clone()
    }

    pub(super) fn record_vacate(&self, package: PackageId) {
        let mut i = self.0.borrow_mut();
        i.vacated.push(package);
        let at = i.calls.len();
        i.vacate_marks.push((package, at));
    }

    /// Was `PackageCode::vacate` of `package` called before the first `call` in the log (and is `call` in the log)? The two logs are one order here.
    pub fn vacated_before(&self, package: PackageId, call: SeamCall) -> bool {
        let i = self.0.borrow();
        let Some(at) = i.calls.iter().position(|c| *c == call) else {
            return false;
        };
        i.vacate_marks.iter().any(|&(p, n)| p == package && n <= at)
    }

    /// Records a `quiet` ask: `Wait` while waits are scripted, then `Stuck` if the package sticks, else `Yes`.
    pub(super) fn take_quiet(&self, package: PackageId) -> dkrt_tables::Quiet {
        use dkrt_tables::Quiet;
        let mut i = self.0.borrow_mut();
        i.quiet_asks.push(package);
        if Self::count_down(&mut i.quiet_waits, package) {
            return Quiet::Wait;
        }
        let at = i.calls.len();
        i.idle_marks.push((package, at));
        if i.stuck.contains(&package) {
            Quiet::Stuck
        } else {
            Quiet::Yes
        }
    }

    /// Were the rows of `package` idle (`quiet` answered other than `Wait`) before the first `call` in the log?
    pub fn idle_before(&self, package: PackageId, call: SeamCall) -> bool {
        let i = self.0.borrow();
        let Some(at) = i.calls.iter().position(|c| *c == call) else {
            return false;
        };
        i.idle_marks.iter().any(|&(p, n)| p == package && n <= at)
    }

    /// The services of the last `attach` or `detach` of `consumer`, in the order the call gave them.
    pub fn walk_of(&self, consumer: PackageId) -> Vec<PackageId> {
        let i = self.0.borrow();
        i.walks
            .iter()
            .rev()
            .find(|(c, _)| *c == consumer)
            .map(|(_, s)| s.clone())
            .unwrap_or_default()
    }

    pub(super) fn walk(&self, consumer: PackageId, services: &[PackageId]) {
        self.0
            .borrow_mut()
            .walks
            .push((consumer, services.to_vec()));
    }

    /// Records `call`; the status of a matching fault, once.
    pub(super) fn record(&self, call: SeamCall) -> Result<(), Status> {
        let mut i = self.0.borrow_mut();
        i.calls.push(call);
        match call {
            SeamCall::Activate(p) => i.ticking.push(p),
            SeamCall::Deactivate(p) => i.ticking.retain(|&q| q != p),
            SeamCall::Detach(c) => {
                let i = &mut *i;
                i.work_on_detach.retain(|&(consumer, service, ticks)| {
                    if consumer == c {
                        i.work.push((service, ticks));
                    }
                    consumer != c
                });
            }
            _ => {}
        }
        match i.faults.iter().position(|(c, _)| *c == call) {
            Some(k) => Err(i.faults.remove(k).1),
            None => Ok(()),
        }
    }

    /// Whether the `attach` of `package` answers pending now (counts one down).
    pub(super) fn take_pending_attach(&self, package: PackageId) -> bool {
        Self::count_down(&mut self.0.borrow_mut().attach_pending, package)
    }

    /// Whether the `detach` of `package` answers pending now (counts one down).
    pub(super) fn take_pending_detach(&self, package: PackageId) -> bool {
        Self::count_down(&mut self.0.borrow_mut().detach_pending, package)
    }

    fn count_down(list: &mut [(PackageId, usize)], package: PackageId) -> bool {
        match list.iter_mut().find(|(p, n)| *p == package && *n > 0) {
            Some((_, n)) => {
                *n -= 1;
                true
            }
            None => false,
        }
    }

    /// Whether a restore of `package` answers busy now (counts one down).
    pub(super) fn take_busy(&self, package: PackageId) -> bool {
        let mut i = self.0.borrow_mut();
        match i.busy.iter_mut().find(|(p, n)| *p == package && *n > 0) {
            Some((_, n)) => {
                *n -= 1;
                true
            }
            None => false,
        }
    }
}
