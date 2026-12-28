use super::bring_up::Request;
use super::leave::Outcome;
use super::pending_take_down::{Op, PendingTakeDown};
use super::{LifecycleError, OperationReport, PackageManager};
use crate::package::{Linker, Manifest, PackageCode, PackageInstaller, PackageMemory};
use crate::steps::Steps;
use crate::PackageId;
use dkrt_sdk::E_BUSY;

impl<M, P, L, I, H> PackageManager<M, P, L, I, H>
where
    M: Manifest,
    P: PackageMemory,
    L: Linker,
    I: PackageInstaller,
    H: PackageCode,
{
    /// Takes `id` down: its live consumers first, then `id`, then the services left with no consumer and no pin. Every service of that closure is asked
    /// `can_stop` before anything is touched. `id` loses its pin. A step that answers "not yet" stops it with [`LifecycleError::Busy`], and
    /// [`PackageManager::step`] goes on with it. While it waits, every other operation is refused with [`LifecycleError::RestorePending`].
    pub fn unload(&mut self, id: PackageId) -> Result<OperationReport, LifecycleError> {
        self.refuse_while_pending()?;
        if !self.live.contains(id) {
            return Err(LifecycleError::NotLive { package: id });
        }
        let order = self.graph.take_down_order(id, &self.live);
        self.refuse_held(&order)?;
        self.ask_can_stop(&order)?;
        self.graph.set_pinned(id, false);
        self.take_down(PendingTakeDown::unload(order))
    }

    /// The services nothing needs that say they may go (`can_leave` and `can_stop`); one that refuses stays, with the services it needs. The flag says that one
    /// of them refused with `E_BUSY` only: ask again later. Nothing is touched.
    pub fn unneeded(&mut self) -> (Steps, bool) {
        let host = &mut self.host;
        let progress = &self.progress;
        let mut busy = false;
        let order = self.graph.unneeded(&self.live, |p| {
            if progress.held(p) || !host.can_leave(p) {
                return false;
            }
            let answer = host.can_stop(p);
            busy |= answer == Err(E_BUSY);
            answer.is_ok()
        });
        (order, busy)
    }

    /// Takes down `order`, the list [`PackageManager::unneeded`] just gave, at the end of a change.
    pub fn take_down_unneeded(&mut self, order: Steps) -> Result<OperationReport, LifecycleError> {
        self.refuse_while_pending()?;
        if order.is_empty() {
            return Ok(OperationReport::default());
        }
        self.take_down(PendingTakeDown::unload(order))
    }

    /// Asks the pending take-down's step again, outside [`PackageManager::step`] and without counting a pass. The report holds everything the take-down
    /// brought down, including what earlier attempts finished. Refused with [`LifecycleError::NothingPending`] when no take-down waits.
    pub fn retry_pending(&mut self) -> Result<OperationReport, LifecycleError> {
        if self.pending_take_down.is_none() {
            return Err(LifecycleError::NothingPending);
        }
        let mut report = OperationReport::default();
        self.run_pending_take_down(&mut report)?;
        Ok(report)
    }

    /// Whether `id` and its live consumers may go down now: the refusals of [`PackageManager::take_down_closure`] and the questions of [`PackageManager::unload`] for the
    /// closure that `take_down_closure` takes down. Nothing is touched. A caller that must refuse before it changes anything (the live job's check) asks this first.
    pub fn check_stop(&mut self, id: PackageId) -> Result<(), LifecycleError> {
        self.refuse_while_pending()?;
        if !self.live.contains(id) {
            return Err(LifecycleError::NotLive { package: id });
        }
        let order = self.graph.reload_order(id, &self.live);
        self.refuse_held(&order)?;
        self.ask_can_stop(&order)
    }

    /// Takes `id` and its live consumers down (consumers first) and nothing else: the services `id` needs stay up even when nothing needs them any more, and no pin
    /// changes. It asks no `can_stop` ([`PackageManager::check_stop`] does, and a failed DSP part cannot be refused). This is the take-down that the live job splits from its
    /// load, and the one of a failed DSP part. A step that answers "not yet" stops it with [`LifecycleError::Busy`];
    /// [`PackageManager::step`] goes on with it.
    pub fn take_down_closure(&mut self, id: PackageId) -> Result<OperationReport, LifecycleError> {
        self.refuse_while_pending()?;
        if !self.live.contains(id) {
            return Err(LifecycleError::NotLive { package: id });
        }
        let order = self.graph.reload_order(id, &self.live);
        self.refuse_held(&order)?;
        self.take_down(PendingTakeDown::unload(order))
    }

    /// Asks every package of `order` whether it may stop; the first refusal is the answer. A service answers for itself; a module answers for what its services hold
    /// for it (the host asks every service's `can_stop`).
    pub(super) fn ask_can_stop(&mut self, order: &Steps) -> Result<(), LifecycleError> {
        for &p in order.as_slice() {
            self.host
                .can_stop(p)
                .map_err(|status| LifecycleError::CannotStop { package: p, status })?;
        }
        Ok(())
    }

    /// Refuses `order` when a package of it needs a restart.
    pub(super) fn refuse_held(&self, order: &Steps) -> Result<(), LifecycleError> {
        match order.as_slice().iter().find(|&&p| self.progress.held(p)) {
            Some(&package) => Err(LifecycleError::RestartNeeded { package }),
            None => Ok(()),
        }
    }

    /// Starts `work` and runs it as far as it goes: the report of a take-down that ended.
    pub(super) fn take_down(
        &mut self,
        work: PendingTakeDown,
    ) -> Result<OperationReport, LifecycleError> {
        self.pending_take_down = Some(work);
        let mut report = OperationReport::default();
        self.run_pending_take_down(&mut report)?;
        Ok(report)
    }

    /// Takes down the packages left in the pending work, in order. A step that answers "not yet" keeps the work; at the end of a reload the packages come back
    /// up. What it did is added to `report`, a refused bring-up of a reload included.
    pub(super) fn run_pending_take_down(
        &mut self,
        report: &mut OperationReport,
    ) -> Result<(), LifecycleError> {
        let mut work = self
            .pending_take_down
            .expect("run_pending_take_down needs a pending take-down");
        while let Some(&p) = work.todo.as_slice().first() {
            let outcome = self.leave(p, work.op == Op::Reload)?;
            work.todo.remove(p);
            work.down.push(p);
            if outcome == Outcome::Retained {
                work.retained.push(p);
            }
            self.pending_take_down = Some(work);
        }
        self.pending_take_down = None;
        for &p in work.down.as_slice() {
            report.taken_down.push(p);
        }
        for &p in work.retained.as_slice() {
            report.restart_needed.push(p);
        }
        if work.op == Op::Reload {
            let order = self
                .graph
                .bring_up_order(work.rebuild.as_slice(), &self.live)
                .map_err(LifecycleError::Graph)?;
            let request = Request {
                roots: work.rebuild.as_slice(),
                pin: false,
                stop_on_failure: true,
                // the services that came back have fresh state: the host numbers the keys again (`PackageCode::services_up`) before the first consumer starts
                numbering: true,
            };
            self.run_bring_up(&order, &request, report);
            if let Some(refused) = report.refused().first() {
                return Err(refused.reason);
            }
        }
        Ok(())
    }
}
