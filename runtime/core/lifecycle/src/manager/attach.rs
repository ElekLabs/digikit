use super::pending_take_down::PendingTakeDown;
use super::{LifecycleError, OperationReport, PackageManager};
use crate::package::{Linker, Manifest, PackageCode, PackageInstaller, PackageMemory};
use crate::state::State;
use crate::PackageId;
use dkrt_abi::provider::Step as Attach;

impl<M, P, L, I, H> PackageManager<M, P, L, I, H>
where
    M: Manifest,
    P: PackageMemory,
    L: Linker,
    I: PackageInstaller,
    H: PackageCode,
{
    /// The attaches of one pass of [`PackageManager::step`].
    pub(super) fn step_attaching(&mut self, report: &mut OperationReport) {
        // an attach that failed while another take-down was pending waits for it: no attach call is made again, only the take-down is
        for p in self.progress.attach_failed() {
            if let Some(reason) = self.progress.attach_failure(p) {
                self.fail_attach(p, reason, report);
            }
        }
        for p in self.progress.attaching() {
            let services = self.attach_order(p);
            match self.host.attach(p, services.as_slice()) {
                Ok(Attach::Done) => {
                    self.progress.set(p, State::Active);
                    report.brought_up.push(p);
                }
                Ok(Attach::Pending) => {
                    if self.progress.wait_one_more(p) > self.pass_limit {
                        self.fail_attach(p, LifecycleError::AttachTimeout { package: p }, report);
                    } else {
                        report.attaching.push(p);
                    }
                }
                Err(status) => {
                    // the host undid its walk (an `Err` leaves nothing attached)
                    self.progress.set_attached(p, false);
                    let reason = LifecycleError::Failed {
                        package: p,
                        entering: State::Active,
                        status,
                    };
                    self.fail_attach(p, reason, report);
                }
            }
        }
    }

    /// Gives up the attach of `p` that is pending (a caller that decided it takes too long, as the live job's timeout): the closure goes down as for a failed attach. `reason` is
    /// what the report says. `NotLive` when `p` is not attaching.
    pub fn cancel_attach(
        &mut self,
        p: PackageId,
        reason: LifecycleError,
    ) -> Result<OperationReport, LifecycleError> {
        if self.progress.state(p) != Some(State::Attaching) {
            return Err(LifecycleError::NotLive { package: p });
        }
        self.refuse_while_pending()?;
        let mut report = OperationReport::default();
        self.fail_attach(p, reason, &mut report);
        Ok(report)
    }

    /// The attach of `p` failed: it loses its pin, its closure goes down (consumers first, no service) and the report says why. A take-down already waiting keeps its place:
    /// `p` stays `Attaching`, marked failed, for the next pass.
    fn fail_attach(&mut self, p: PackageId, reason: LifecycleError, report: &mut OperationReport) {
        if self.pending_take_down.is_some() {
            self.progress.set_attach_failed(p, reason);
            report.attaching.push(p);
            return;
        }
        report.refused.push(p, reason);
        self.graph.set_pinned(p, false);
        let order = self.graph.reload_order(p, &self.live);
        self.pending_take_down = Some(PendingTakeDown::unload(order));
        self.go_on_with_take_down(report);
    }
}
