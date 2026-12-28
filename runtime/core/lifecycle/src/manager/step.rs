//! The one driver of what waits: every step of a way out that answered "not yet" is asked again here, once per UI pass, with or without a caller that asked for it.
use super::{LifecycleError, OperationReport, PackageManager};
use crate::package::{Linker, Manifest, PackageCode, PackageInstaller, PackageMemory};
use crate::steps::Steps;
use crate::PackageId;

/// The passes between two asks of a held package. It has not moved within the pass limit, so it is in no hurry: 256 passes are 2 to 9 seconds of a UI loop at
/// 30 to 120 passes a second, soon enough for a user who waits for RESTART NEEDED to clear, and one ask in 256 costs nothing that shows.
pub const HELD_ASK_EVERY: u32 = 256;

impl<M, P, L, I, H> PackageManager<M, P, L, I, H>
where
    M: Manifest,
    P: PackageMemory,
    L: Linker,
    I: PackageInstaller,
    H: PackageCode,
{
    /// One UI pass of what waits (the runtime calls it once per pass). `None` when nothing is due: nothing leaves, no attach is open and no held package is to be
    /// asked, so no report is built.
    /// Else:
    ///
    /// - the pending take-down goes on (its bring-up again at the end of a reload). A package that has waited in one step for more than the manager's
    ///   `pass_limit` passes, or whose restore failed, is held: the report's `restart_needed` names it, it stays with the services it needs, and the rest of the
    ///   take-down goes on;
    /// - each held package is asked again every [`HELD_ASK_EVERY`] passes, so that one that does end after all is gone (the report's `taken_down`);
    /// - each package in `Attaching` is attached again (`PackageCode::attach`, in package order): `Done` makes it `Active` (the report's `brought_up`), `Pending`
    ///   keeps it (the report's `attaching`), and a refusal, or more passes pending than the `pass_limit`, takes its closure down here (the report's `refused`
    ///   has the package and why, its `taken_down` the packages that went).
    ///
    /// A failed attach waits for a take-down that is pending already (one at a time): the package stays in `Attaching` as a failed attach (it is not attached
    /// again) and a later pass takes it down.
    pub fn step(&mut self) -> Option<OperationReport> {
        self.passes = self.passes.wrapping_add(1);
        let due = if self.passes.is_multiple_of(HELD_ASK_EVERY) {
            self.progress.all_held()
        } else {
            Steps::new()
        };
        if self.pending_take_down.is_none() && due.is_empty() && !self.is_attaching() {
            return None;
        }
        let mut report = OperationReport::default();
        for &p in due.as_slice() {
            if let Ok(outcome) = self.leave(p, false) {
                report.taken_down.push(p);
                if outcome == super::leave::Outcome::Retained {
                    report.restart_needed.push(p);
                }
            }
        }
        if self.pending_take_down.is_some() {
            self.go_on_with_take_down(&mut report);
        }
        self.step_attaching(&mut report);
        report.pending = self.progress.pending();
        Some(report)
    }

    /// Runs the pending take-down as far as it goes: what it did is in the report.
    pub(super) fn go_on_with_take_down(&mut self, report: &mut OperationReport) {
        while self.pending_take_down.is_some() {
            let p = match self.run_pending_take_down(report) {
                Err(LifecycleError::Busy { package, task }) => {
                    report.pending_task = task;
                    if self.progress.wait_one_more(package) <= self.pass_limit {
                        return;
                    }
                    package
                }
                Err(LifecycleError::RestoreFailed { package, .. }) => package,
                // ended, or a reload's bring-up was refused (the report says so)
                _ => return,
            };
            self.hold(p, report);
        }
    }

    /// Package `p` will not finish leaving: it is held for a restart, it and the services it needs drop out of the pending take-down, and a reload gives up
    /// bringing anything back.
    fn hold(&mut self, p: PackageId, report: &mut OperationReport) {
        self.progress.set_held(p);
        self.live.insert(p);
        report.restart_needed.push(p);
        let Some(work) = &mut self.pending_take_down else {
            return;
        };
        // consumers come first in `todo`: one pass finds what the kept ones need
        let mut keeps = Steps::new();
        keeps.push(p);
        let todo = work.todo;
        for &q in todo.as_slice() {
            let mut needed = false;
            for &k in keeps.as_slice() {
                needed |= self.graph.services_of(k).any(|s| s == q);
            }
            if needed {
                keeps.push(q);
            }
        }
        for &q in keeps.as_slice() {
            work.todo.remove(q);
        }
        if work.op == super::pending_take_down::Op::Reload {
            report
                .refused
                .push(p, LifecycleError::RestartNeeded { package: p });
            work.op = super::pending_take_down::Op::Unload;
        }
    }
}
