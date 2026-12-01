use super::{
    FakeInstaller, FakeLinker, FakeManifest, FakePackageCode, FakePackageMemory, Pkg, Probe,
    RecordingTrace,
};
use crate::{PackageManager, TracedSeam};
use dkrt_abi::provider::Limit;
use std::vec::Vec;

/// A package manager over the fakes.
pub type FakeManager =
    PackageManager<FakeManifest, FakePackageMemory, FakeLinker, FakeInstaller, FakePackageCode>;

/// A package manager over the fakes with every seam traced to a [`RecordingTrace`].
pub type TracedManager = PackageManager<
    FakeManifest,
    TracedSeam<FakePackageMemory, RecordingTrace>,
    TracedSeam<FakeLinker, RecordingTrace>,
    TracedSeam<FakeInstaller, RecordingTrace>,
    TracedSeam<FakePackageCode, RecordingTrace>,
>;

/// The passes an attach may stay pending in the fake worlds.
pub const ATTACH_LIMIT: u32 = 5;

/// The fake host of `pkgs`: each service declares the pools of its [`Pkg`].
fn host_of(pkgs: &[Pkg], probe: &Probe) -> FakePackageCode {
    let mut host = FakePackageCode::new(probe.clone());
    for p in pkgs {
        let declared: Vec<_> = p
            .resources
            .iter()
            .map(|r| (r.name(), Limit::Fixed(r.limit())))
            .collect();
        host.declares(p.id, declared);
        if let Some(r) = p.rank {
            host.ranks(p.id, r);
        }
        if p.dsp {
            host.has_dsp(p.id);
        }
    }
    host
}

/// A manager for `pkgs`, nothing up, and the probe all its seams record into. Each service declares the pools of its [`Pkg`].
pub fn manager(pkgs: &[Pkg]) -> (FakeManager, Probe) {
    let probe = Probe::default();
    let pm = PackageManager::new(
        FakeManifest::new(pkgs).with_probe(probe.clone()),
        FakePackageMemory::new(probe.clone()),
        FakeLinker::new(probe.clone()),
        FakeInstaller::new(probe.clone()),
        host_of(pkgs, &probe),
        ATTACH_LIMIT,
    )
    .expect("the fake packages form a graph");
    (pm, probe)
}

/// [`manager`] with every seam traced: the probe, and the trace the wrappers report to.
pub fn traced_manager(pkgs: &[Pkg]) -> (TracedManager, Probe, RecordingTrace) {
    let probe = Probe::default();
    let trace = RecordingTrace::default();
    let pm = PackageManager::new(
        FakeManifest::new(pkgs).with_probe(probe.clone()),
        TracedSeam::new(FakePackageMemory::new(probe.clone()), trace.clone()),
        TracedSeam::new(FakeLinker::new(probe.clone()), trace.clone()),
        TracedSeam::new(FakeInstaller::new(probe.clone()), trace.clone()),
        TracedSeam::new(host_of(pkgs, &probe), trace.clone()),
        ATTACH_LIMIT,
    )
    .expect("the fake packages form a graph");
    (pm, probe, trace)
}
