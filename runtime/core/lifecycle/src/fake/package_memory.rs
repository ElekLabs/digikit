use super::{Probe, SeamCall};
use crate::{PackageId, PackageMemory};
use dkrt_abi::provider::{Status, Step};

/// Places package `n` at `0x1000 * (n + 1)`.
pub struct FakePackageMemory {
    probe: Probe,
}

impl FakePackageMemory {
    pub fn new(probe: Probe) -> Self {
        FakePackageMemory { probe }
    }
}

impl PackageMemory for FakePackageMemory {
    fn place(&mut self, package: PackageId) -> Result<u32, Status> {
        self.probe.record(SeamCall::Place(package))?;
        Ok(0x1000 * (package.0 as u32 + 1))
    }

    fn free(&mut self, package: PackageId) -> Step {
        let _ = self.probe.record(SeamCall::Free(package));
        if self.probe.take_pending_free(package) {
            Step::Pending
        } else {
            Step::Done
        }
    }

    fn retain(&mut self, package: PackageId) {
        let _ = self.probe.record(SeamCall::Retain(package));
    }
}
