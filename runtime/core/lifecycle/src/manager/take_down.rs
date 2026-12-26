use super::bring_up::Request;
use super::free_when_idle::Outcome;
use super::pending_take_down::{Op, PendingTakeDown};
use super::{LifecycleError, OperationReport, PackageManager};
use crate::install::InstallError;
use crate::package::{Linker, Manifest, PackageCode, PackageInstaller, PackageMemory};
use crate::state::State;
use crate::steps::Steps;
use crate::PackageId;
use dkrt_abi::provider::Step;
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
    /// `can_stop` before anything is touched. `id` loses its pin. A restore that answers busy stops the take-down with [`LifecycleError::Busy`]: finish it
    /// with [`PackageManager::retry_pending`]. While it waits, every other operation is refused with [`LifecycleError::RestorePending`].
    pub fn unload(&mut self, id: PackageId) -> Result<OperationReport, LifecycleError> {
        self.refuse_while_pending()?;
        if !self.live.contains(id) {
            return Err(LifecycleError::NotLive { package: id });
        }
        let order = self.graph.take_down_order(id, &self.live);
        self.ask_can_stop(&order)?;
        self.graph.set_pinned(id, false);
        self.pending_take_down = Some(PendingTakeDown {
            op: Op::Unload,
            todo: order,
            rebuild: Steps::new(),
            down: Steps::new(),
            retained: Steps::new(),
            by_manager: false,
        });
        self.run_pending_take_down()
    }

    /// The services nothing needs that say they may go (`can_leave` and `can_stop`); one that refuses stays, with the services it needs. The flag says that one
    /// of them refused with `E_BUSY` only: ask again later. Nothing is touched.
    pub fn unneeded(&mut self) -> (Steps, bool) {
        let host = &mut self.host;
        let mut busy = false;
        let order = self.graph.unneeded(&self.live, |p| {
            if !host.can_leave(p) {
                return false;
            }
            let answer = host.can_stop(p);
            busy |= answer == Err(E_BUSY);
            answer.is_ok()
        });
        (order, busy)
    }

    /// Takes down `order`, the list [`PackageManager::unneeded`] just gave, at the end of a change. A busy restore keeps the rest pending and
    /// [`PackageManager::step`] goes on with it.
    pub fn take_down_unneeded(&mut self, order: Steps) -> Result<OperationReport, LifecycleError> {
        self.refuse_while_pending()?;
        if order.is_empty() {
            return Ok(OperationReport::default());
        }
        self.pending_take_down = Some(PendingTakeDown {
            op: Op::Unload,
            todo: order,
            rebuild: Steps::new(),
            down: Steps::new(),
            retained: Steps::new(),
            by_manager: true,
        });
        self.run_pending_take_down()
    }

    /// Finishes the pending take-down whatever package is busy: the packages left, in order (for a reload then the bring-up again). The report holds
    /// everything the take-down brought down, including what earlier attempts finished. A restore that is busy or fails again stops it again with the
    /// same error and keeps the rest pending. Refused with [`LifecycleError::NothingPending`] when no take-down waits.
    pub fn retry_pending(&mut self) -> Result<OperationReport, LifecycleError> {
        if self.pending_take_down.is_none() {
            return Err(LifecycleError::NothingPending);
        }
        self.run_pending_take_down()
    }

    /// Whether `id` and its live consumers may go down now: the refusals of [`PackageManager::take_down_closure`] and the questions of [`PackageManager::unload`] for the
    /// closure that `take_down_closure` takes down. Nothing is touched. A caller that must refuse before it changes anything (the live job's check) asks this first.
    pub fn check_stop(&mut self, id: PackageId) -> Result<(), LifecycleError> {
        self.refuse_while_pending()?;
        if !self.live.contains(id) {
            return Err(LifecycleError::NotLive { package: id });
        }
        let order = self.graph.reload_order(id, &self.live);
        self.ask_can_stop(&order)
    }

    /// Takes `id` and its live consumers down (consumers first) and nothing else: the services `id` needs stay up even when nothing needs them any more, and no pin
    /// changes. It asks no `can_stop` ([`PackageManager::check_stop`] does, and a failed DSP part cannot be refused). This is the take-down that the live job splits from its
    /// load, and the one of a failed DSP part. A restore that answers busy stops it with [`LifecycleError::Busy`]; finish it with [`PackageManager::retry_pending`].
    pub fn take_down_closure(&mut self, id: PackageId) -> Result<OperationReport, LifecycleError> {
        self.refuse_while_pending()?;
        if !self.live.contains(id) {
            return Err(LifecycleError::NotLive { package: id });
        }
        let order = self.graph.reload_order(id, &self.live);
        self.pending_take_down = Some(PendingTakeDown {
            op: Op::Unload,
            todo: order,
            rebuild: Steps::new(),
            down: Steps::new(),
            retained: Steps::new(),
            by_manager: false,
        });
        self.run_pending_take_down()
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

    /// Takes down the packages left in the pending work, in order. A busy restore or a pending detach keeps the work for a retry; at the end of a reload the packages come
    /// back up.
    pub(super) fn run_pending_take_down(&mut self) -> Result<OperationReport, LifecycleError> {
        let mut work = self
            .pending_take_down
            .expect("run_pending_take_down needs a pending take-down");
        while let Some(&p) = work.todo.as_slice().first() {
            let done = self.take_down_package(p, work.op == Op::Reload);
            self.pending_take_down = Some(work);
            let outcome = done?;
            work.todo.remove(p);
            work.down.push(p);
            if outcome == Outcome::Retained {
                work.retained.push(p);
            }
            self.pending_take_down = Some(work);
        }
        self.pending_take_down = None;
        let mut report = OperationReport {
            taken_down: work.down,
            retained: work.retained,
            ..OperationReport::default()
        };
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
            self.run_bring_up(&order, &request, &mut report);
            if let Some(refused) = report.refused().first() {
                return Err(refused.reason);
            }
        }
        Ok(report)
    }

    /// Takes one package down from the state it reached: `wind_down` (detach, vacate its rows, release its claims and pools, restore its entries, export its state for a reload, stop),
    /// then `free_when_idle` (wait until its rows are idle, unbind, free). A restore that does not finish leaves the package in `RestorePending` (still counted live; a retry starts at
    /// the restore); rows that are not idle leave it in `Retiring` (a retry runs only the wait). Answers whether the memory was freed or retained.
    pub(super) fn take_down_package(
        &mut self,
        p: PackageId,
        reload: bool,
    ) -> Result<Outcome, LifecycleError> {
        let Some(state) = self.progress.state(p) else {
            self.live.remove(p);
            return Ok(Outcome::Freed);
        };
        if state != State::Retiring {
            self.wind_down(p, state, reload)?;
        }
        self.free_when_idle(p, state)
    }

    /// Steps 1 to 4 of a take-down, each run once: detach from the services (a pending answer keeps `Detaching`), vacate the rows (idempotent), deactivate, release the claims,
    /// restore the entries, export the state (a reload), stop. A package that was started ends in `Retiring`.
    fn wind_down(
        &mut self,
        p: PackageId,
        state: State,
        reload: bool,
    ) -> Result<(), LifecycleError> {
        if self.progress.attached(p) {
            let services = self.attach_order(p);
            if self.host.detach(p, services.as_slice()) == Step::Pending {
                // a service is not done giving back (a payload retire): the package stays attached and counted live, and a retry asks again
                self.progress.set(p, State::Detaching);
                return Err(LifecycleError::Busy {
                    package: p,
                    task: None,
                });
            }
        }
        self.progress.set_attached(p, false);
        if state >= State::Started {
            // the rows the package leases and, for a service, holds: new readers see the vacant values before anything else is undone
            self.host.vacate(p);
        }
        // nothing is public while its entries are restored; a retry of a busy restore has done it (a package that waited in `Detaching` has not)
        if state >= State::Activated && state < State::RestorePending {
            self.host.deactivate(p);
        }
        if state >= State::Started {
            self.release_resources(p);
        }
        if state >= State::Installed {
            if let Err(error) = self.installer.restore(p) {
                self.progress.set(p, State::RestorePending);
                return Err(if let InstallError::Busy { task } = error {
                    LifecycleError::Busy { package: p, task }
                } else {
                    LifecycleError::RestoreFailed { package: p, error }
                });
            }
        }
        if reload && state >= State::Started {
            // final: the entries are back and nothing enters the service any more; a retry of a busy restore gets here once
            self.host.export_state(p);
        }
        if state >= State::Started {
            self.host.stop(p);
            self.progress.set(p, State::Retiring);
        }
        Ok(())
    }
}
