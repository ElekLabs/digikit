use crate::{PackageId, PackageMemory, Step, Trace, TracedSeam};
use dkrt_abi::provider::{Status, Step as Pace};

impl<S: PackageMemory, T: Trace> PackageMemory for TracedSeam<S, T> {
    fn place(&mut self, package: PackageId) -> Result<u32, Status> {
        self.run(
            Step::Place,
            package,
            |s| s.place(package),
            |r| r.as_ref().err().copied().unwrap_or(0),
        )
    }

    fn free(&mut self, package: PackageId) -> Pace {
        self.run(Step::Free, package, |s| s.free(package), |step| step.code())
    }

    fn retain(&mut self, package: PackageId) {
        self.inner.retain(package)
    }
}
