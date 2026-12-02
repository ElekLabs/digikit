use super::{LifecycleError, PackageManager};
use crate::package::{Linker, Manifest, PackageCode, PackageInstaller, PackageMemory};
use crate::state::State;
use crate::PackageId;
use dkrt_tables::Quiet;

/// What became of a package's memory at the end of its take-down.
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
    /// Step 5 of a take-down: wait until the rows the package left are idle ([`PackageCode::quiet`]), then unbind and free it. `Wait` stops with [`LifecycleError::Busy`] and
    /// leaves the package in `Retiring`, so a retry runs this step alone. `Stuck` retains the memory ([`PackageMemory::retain`]), unbinds the package and ends the take-down. A package
    /// that was never started has no rows and skips the wait. `state` is the state the take-down began in.
    pub(super) fn free_when_idle(
        &mut self,
        p: PackageId,
        state: State,
    ) -> Result<Outcome, LifecycleError> {
        let mut outcome = Outcome::Freed;
        if state >= State::Started {
            match self.host.quiet(p) {
                Quiet::Yes => {}
                Quiet::Wait => {
                    return Err(LifecycleError::Busy {
                        package: p,
                        task: None,
                    })
                }
                Quiet::Stuck => outcome = Outcome::Retained,
            }
        }
        if state >= State::Linked {
            self.linker.unbind(p);
        }
        match outcome {
            Outcome::Freed => self.placer.free(p),
            Outcome::Retained => self.placer.retain(p),
        }
        self.live.remove(p);
        self.progress.remove(p);
        Ok(outcome)
    }
}
