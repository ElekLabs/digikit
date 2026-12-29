use super::{Probe, SeamCall};
use crate::{LiveSet, PackageCode, PackageGraph, PackageId};
use dkrt_abi::provider::{Declarations, Limit, Status, Step};
use dkrt_sdk::E_BUSY;
use dkrt_tables::Quiet;
use std::vec::Vec;

/// Declares what it was told per package (nothing for a package it was not told about).
pub struct FakePackageCode {
    probe: Probe,
    declared: Vec<(PackageId, Vec<(u32, Limit)>)>,
    dsp: Vec<PackageId>,
    ranks: Vec<(PackageId, u32)>,
}

impl FakePackageCode {
    pub fn new(probe: Probe) -> Self {
        FakePackageCode {
            probe,
            declared: Vec::new(),
            dsp: Vec::new(),
            ranks: Vec::new(),
        }
    }

    /// `package` has a DSP part: `start_dsp` answers `true` for it.
    pub fn has_dsp(&mut self, package: PackageId) {
        self.dsp.push(package);
    }

    /// `service`'s callbacks run at `rank`.
    pub fn ranks(&mut self, service: PackageId, rank: u32) {
        self.ranks.push((service, rank));
    }

    /// `package`'s `start` declares these resources (replacing an earlier answer).
    pub fn declares(&mut self, package: PackageId, resources: Vec<(u32, Limit)>) {
        self.declared.retain(|(p, _)| *p != package);
        self.declared.push((package, resources));
    }
}

impl PackageCode for FakePackageCode {
    fn start(&mut self, package: PackageId) -> Result<Declarations, Status> {
        self.probe.record(SeamCall::Start(package))?;
        let mut d = Declarations::new();
        if let Some((_, rs)) = self.declared.iter().find(|(p, _)| *p == package) {
            for &(name, limit) in rs {
                d.resource(name, limit)?;
            }
        }
        Ok(d)
    }

    fn activate(&mut self, package: PackageId) -> Result<(), Status> {
        self.probe.record(SeamCall::Activate(package))
    }

    fn deactivate(&mut self, package: PackageId) {
        let _ = self.probe.record(SeamCall::Deactivate(package));
    }

    fn services_up(&mut self, _graph: &PackageGraph, _live: &LiveSet) {
        let _ = self.probe.record(SeamCall::ServicesUp);
    }

    fn attach_rank(&self, service: PackageId) -> u32 {
        match self.ranks.iter().find(|(p, _)| *p == service) {
            Some(&(_, r)) => r,
            None => service.0 as u32,
        }
    }

    fn attach(&mut self, consumer: PackageId, services: &[PackageId]) -> Result<Step, Status> {
        self.probe.walk(consumer, services);
        self.probe.run_attach_work(consumer);
        self.probe.record(SeamCall::Attach(consumer))?;
        Ok(if self.probe.take_pending_attach(consumer) {
            Step::Pending
        } else {
            Step::Done
        })
    }

    fn detach(&mut self, consumer: PackageId, services: &[PackageId]) -> Step {
        self.probe.walk(consumer, services);
        let _ = self.probe.record(SeamCall::Detach(consumer));
        if self.probe.take_pending_detach(consumer) {
            Step::Pending
        } else {
            Step::Done
        }
    }

    fn can_stop(&mut self, package: PackageId) -> Result<(), Status> {
        self.probe.record(SeamCall::CanStop(package))?;
        if self.probe.working(package) {
            return Err(E_BUSY);
        }
        Ok(())
    }

    fn can_leave(&mut self, package: PackageId) -> bool {
        !self.probe.stays_up(package)
    }

    fn export_state(&mut self, package: PackageId) {
        let _ = self.probe.record(SeamCall::ExportState(package));
    }

    fn import_state(&mut self, package: PackageId) -> Result<(), Status> {
        self.probe.record(SeamCall::ImportState(package))
    }

    fn vacate(&mut self, package: PackageId) {
        self.probe.record_vacate(package);
    }

    fn quiet(&mut self, package: PackageId) -> Quiet {
        self.probe.take_quiet(package)
    }

    fn stop(&mut self, package: PackageId) -> Step {
        let _ = self.probe.record(SeamCall::Stop(package));
        if self.probe.take_pending_stop(package) || self.probe.working(package) {
            Step::Pending
        } else {
            Step::Done
        }
    }

    fn start_dsp(&mut self, package: PackageId) -> bool {
        let has = self.dsp.contains(&package);
        if has {
            let _ = self.probe.record(SeamCall::StartDsp(package));
        }
        has
    }
}
