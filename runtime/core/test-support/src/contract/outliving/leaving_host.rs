//! A manager of the service of a [`Lifecycle`] and one module that needs it, whose calls into the two packages reach the real service.
use super::super::*;
use crate::provider_driver::{Provided, Recipe};
use core::cell::Cell;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::{Declarations, Provider, Status, Step};
use dkrt_lifecycle::fake::{
    FakeInstaller, FakeLinker, FakeManifest, FakePackageMemory, Pkg, Probe,
};
use dkrt_lifecycle::{PackageCode, PackageManager};

/// The module: record 0 of the lifecycle.
pub(super) const MODULE: PackageId = PackageId(0);
pub(super) const SERVICE: PackageId = PackageId(1);

/// What the runtime's `RtPackageCode` does for these two packages, over the service in this process.
pub(super) struct LeavingHost<'a, 'f, R: Recipe> {
    l: &'a Lifecycle<'f, Provided<R>>,
    ticking: Cell<bool>,
}

impl<R: Recipe> LeavingHost<'_, '_, R> {
    /// Whether the tick of the service runs: between `activate` and `deactivate`.
    pub(super) fn ticks(&self) -> bool {
        self.ticking.get()
    }

    fn may_stop(&self) -> Result<(), Status> {
        let core = &self.l.core;
        core.within(|| crate::subject::<R::P, _>(|s| Provider::can_stop(s, core)))
    }
}

impl<R: Recipe> PackageCode for LeavingHost<'_, '_, R> {
    fn start(&mut self, _: PackageId) -> Result<Declarations, Status> {
        Ok(Declarations::new())
    }
    fn activate(&mut self, package: PackageId) -> Result<(), Status> {
        if package == SERVICE {
            self.ticking.set(true);
        }
        Ok(())
    }
    fn deactivate(&mut self, package: PackageId) {
        if package == SERVICE {
            self.ticking.set(false);
        }
    }
    fn attach(&mut self, _: PackageId, _: &[PackageId]) -> Result<Step, Status> {
        Ok(Step::Done)
    }
    fn detach(&mut self, consumer: PackageId, _: &[PackageId]) -> Step {
        if consumer == MODULE {
            self.l.unload(0);
        }
        Step::Done
    }
    fn can_stop(&mut self, package: PackageId) -> Result<(), Status> {
        if package == SERVICE {
            self.may_stop()
        } else {
            Ok(())
        }
    }
    fn stop(&mut self, package: PackageId) -> Step {
        if package == SERVICE && self.may_stop().is_err() {
            Step::Pending
        } else {
            Step::Done
        }
    }
}

type Manager<'a, 'f, R> = PackageManager<
    FakeManifest,
    FakePackageMemory,
    FakeLinker,
    FakeInstaller,
    LeavingHost<'a, 'f, R>,
>;

/// The manager, nothing up: `load(MODULE)` brings both up.
pub(super) fn manager_over<'a, 'f, R: Recipe>(
    l: &'a Lifecycle<'f, Provided<R>>,
) -> Manager<'a, 'f, R> {
    let probe = Probe::default();
    PackageManager::new(
        FakeManifest::new(&[
            Pkg::service(SERVICE.0, "svc", 0x010000),
            Pkg::module(MODULE.0).needs("svc", 0x010000),
        ]),
        FakePackageMemory::new(probe.clone()),
        FakeLinker::new(probe.clone()),
        FakeInstaller::new(probe),
        LeavingHost {
            l,
            ticking: Cell::new(false),
        },
        // no bound of the manager within the passes of the case
        u32::MAX,
    )
    .expect("two packages form a graph")
}
