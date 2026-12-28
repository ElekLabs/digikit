//! The one way out of a package: detach it, let a service finish its own work, unpublish it (vacate its rows, deactivate), restore its entries, wait for the readers of
//! its rows, stop, release its claims, free.
//!
//! A wait is asked while everything it needs still runs. A service's own work may end only through its tick, and a consumer's detach may begin such work, so the
//! service is asked `can_stop` after its consumers have left and before `deactivate` stops the tick. The yes and the `deactivate` are in one call: the ticks and the
//! calls that begin work run on the task that runs this one, so nothing begins work between the two. What a hook records from another task is not work of the service
//! until its tick takes it.
//!
//! The readers come before the stop, since one that holds an old row may still be inside the package's code; the claims go back once nothing can use them. Each step that answers "not yet" leaves
//! the package in its state; the next call goes on there.
use super::{LifecycleError, PackageManager};
use crate::install::InstallError;
use crate::package::{Linker, Manifest, PackageCode, PackageInstaller, PackageMemory};
use crate::state::State;
use crate::PackageId;
use dkrt_abi::provider::Step;
use dkrt_tables::Quiet;

/// What became of a package's memory when it left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Freed,
    /// Its rows never became idle: the block stays claimed until restart.
    Retained,
}

impl<M, P, L, I, H> PackageManager<M, P, L, I, H>
where
    M: Manifest,
    P: PackageMemory,
    L: Linker,
    I: PackageInstaller,
    H: PackageCode,
{
    /// Takes package `p` as far out as it goes. `Busy` or `RestoreFailed`: it stays in the state of the step that did not finish.
    pub(super) fn leave(&mut self, p: PackageId, reload: bool) -> Result<Outcome, LifecycleError> {
        let (Some(at), Some(reached)) = (self.progress.state(p), self.progress.reached(p)) else {
            self.live.remove(p);
            return Ok(Outcome::Freed);
        };
        let busy = LifecycleError::Busy {
            package: p,
            task: None,
        };
        if at < State::RestorePending {
            self.unpublish(p, reached)?;
        }
        if at <= State::RestorePending {
            if reached >= State::Installed {
                self.restore(p)?;
            }
            if reload && reached >= State::Started {
                // final: the entries are back and nothing enters the service any more
                self.host.export_state(p);
            }
        }
        if reached >= State::Started {
            if at < State::Stopping {
                self.progress.set(p, State::Draining);
                match self.host.quiet(p) {
                    Quiet::Yes => {}
                    Quiet::Wait => return Err(busy),
                    Quiet::Stuck => self.progress.set_stuck(p),
                }
            }
            if at < State::Freeing {
                self.progress.set(p, State::Stopping);
                if self.host.stop(p) == Step::Pending {
                    return Err(busy);
                }
            }
        }
        if at < State::Freeing {
            // stopped: nothing of the package can use what it claimed any more. One that waits or is held keeps its claims and is named as their holder.
            if reached >= State::Started {
                self.release_resources(p);
            }
            if reached >= State::Linked {
                self.linker.unbind(p);
            }
            self.progress.set(p, State::Freeing);
        }
        let outcome = if self.progress.stuck(p) {
            self.placer.retain(p);
            Outcome::Retained
        } else if self.placer.free(p) == Step::Pending {
            return Err(busy);
        } else {
            Outcome::Freed
        };
        self.live.remove(p);
        self.progress.remove(p);
        Ok(outcome)
    }

    /// Detach from the services, wait for the own work of a service, then nothing of `p` is public. A pending detach or work that goes on keeps it in `Detaching`,
    /// public and ticking.
    fn unpublish(&mut self, p: PackageId, reached: State) -> Result<(), LifecycleError> {
        if self.progress.attached(p) {
            let services = self.attach_order(p);
            if self.host.detach(p, services.as_slice()) == Step::Pending {
                // a service is not done giving back (a payload retire)
                return Err(self.stay_detaching(p));
            }
        }
        self.progress.set_attached(p, false);
        // a module's `can_stop` asks what the services do for every module, so only a service is asked here; before `Activated` no tick runs
        let service = self.graph.node(p).is_some_and(|n| n.provides().is_some());
        if service && reached >= State::Activated && self.host.can_stop(p).is_err() {
            return Err(self.stay_detaching(p));
        }
        if reached >= State::Started {
            // the rows the package leases and, for a service, holds: new readers see the vacant values before anything else is undone
            self.host.vacate(p);
        }
        if reached >= State::Activated {
            self.host.deactivate(p);
        }
        Ok(())
    }

    fn stay_detaching(&mut self, p: PackageId) -> LifecycleError {
        self.progress.set(p, State::Detaching);
        LifecycleError::Busy {
            package: p,
            task: None,
        }
    }

    fn restore(&mut self, p: PackageId) -> Result<(), LifecycleError> {
        let Err(error) = self.installer.restore(p) else {
            return Ok(());
        };
        self.progress.set(p, State::RestorePending);
        Err(if let InstallError::Busy { task } = error {
            LifecycleError::Busy { package: p, task }
        } else {
            LifecycleError::RestoreFailed { package: p, error }
        })
    }
}
