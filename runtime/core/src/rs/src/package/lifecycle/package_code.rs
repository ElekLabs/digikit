use super::carried_state::Donor;
use super::service_copy::ServiceCopy;
use super::session::Handle;
use crate::package::handlers::services;
use crate::package::loader::{Images, Registry};
use dkrt_abi::package::PackageId;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::provider::{Declarations, Status, Step};
use dkrt_lifecycle::{LiveSet, PackageCode, PackageGraph};
use dkrt_sdk::OK;
use dkrt_tables::Quiet;

/// The calls into the code of packages, through the rows today's services register and the module's own `init` and `fini`.
///
/// - `start` runs `init` of the file and its commit (`Loader::package_start`): a module's `init` is module code and declares nothing; a service's `init` declares what its
///   header table says and its row joins the table of services at the commit. Nothing is public yet. Today's header has no pools, so the declarations are empty and the
///   manifest's pools are too (RC3 packs them).
/// - `activate` (`Loader::package_activate`) runs after the entries are installed: a service publishes its exports and resident query entry, and the package is live
///   (tick, listing client, intro). `deactivate` undoes it before the entries are restored.
/// - `attach` applies the records of the consumer module, once, over the rows of the services it needs (`Loader::package_attach`): every row's `attach` in the order of the table,
///   then each record in file order to the row that owns its kind (`Records::apply`), so rows the services share are numbered in the order of the file; then the payloads of its
///   header table go to the services that own them (`Loader::package_attach_walk`), and the answer is `Pending` while a service takes one over more than one UI pass (the
///   manager calls `attach` again, `PackageManager::step`). The module's `start` only keeps its section. A module's needs cover the services that own its record kinds (patchkit packs a hard need for each loaded owner of a kind of its
///   `KEYS`). The services' `module_commit` (the records' check, measure and write) still runs for every row in `start`.
/// - `start_dsp` hands the DSP part of an active package to the DSP loader (`Loader::package_start_dsp`); it comes over the UI passes (`Rt::dsp_step`).
/// - `detach` first has the owners of the consumer's payloads give them back (`Payloads::retire`, `Pending` while one is not done), then is `Provider::detach` of the same rows for the consumer's owner id, the last row first: the services free what they hold for it. The consumer's `stop` repeats it for
///   every row; it is idempotent.
/// - `can_stop` of a module asks every row `Provider::can_detach` (a routed effect refuses): the manager asks every package it would take down. It names no
///   consumer. `can_stop` of a service asks its own row's `Provider::can_stop` only.
/// - `vacate` asks every row `Provider::let_go` for a module, right before its rows go, and `quiet` asks again and waits while one is `Pending`: another task is
///   still inside them (`midi`).
/// - `vacate` and `quiet` are the platform tables' part of a take-down (`crate::package::tables`): the rows the package leased or wrote are vacated before its entries are restored,
///   and its memory is freed only when they are idle; `Stuck` rows retain it (`RtPackageMemory::retain`).
/// - `stop` is `fini` and what undoes the file's registrations (`Loader::package_stop`): `Pending` while a file or I/O step, the DSP or the processor of the record
///   has not ended.
pub struct RtPackageCode<P: PackagePlatform, M: Images, R: Registry>(Handle<P, M, R>);

impl<P: PackagePlatform, M: Images, R: Registry> RtPackageCode<P, M, R> {
    pub(super) fn new(h: Handle<P, M, R>) -> Self {
        RtPackageCode(h)
    }
}

/// `Provider::let_go` of every service for `package` if it is a module; `Done` for a service, whose rows wait out the tables' grace instead.
#[inline(never)]
fn let_go(package: PackageId) -> Step {
    if (package.0 as usize) < dkrt_abi::PROVIDER_BASE {
        // SAFETY: the UI task runs the take-down
        unsafe { services().let_go() }
    } else {
        Step::Done
    }
}

impl<P: PackagePlatform, M: Images, R: Registry> PackageCode for RtPackageCode<P, M, R> {
    fn start(&mut self, package: PackageId) -> Result<Declarations, Status> {
        unsafe {
            let (s, l) = self.0.get();
            s.entries_of = None;
            // a service's `start_in` opens its tables now (`CoreApi::table`) and at no other time
            if let Some(t) = crate::package::tables::get() {
                t.begin_start(package);
            }
            let r = l.package_start(package, &mut s.flight, &mut s.entries);
            if let Some(t) = crate::package::tables::get() {
                t.end_start();
            }
            s.track(package, r)?;
            s.entries_of = Some(package);
            Ok(Declarations::new())
        }
    }

    fn activate(&mut self, package: PackageId) -> Result<(), Status> {
        unsafe {
            let (s, l) = self.0.get();
            let r = l.package_activate(package, &mut s.flight);
            let dsp = s.track(package, r)?;
            s.dsp_wanted[package.0 as usize] = dsp;
            Ok(())
        }
    }

    fn deactivate(&mut self, package: PackageId) {
        unsafe {
            let (_, l) = self.0.get();
            l.package_deactivate(package);
        }
    }

    fn services_up(&mut self, graph: &PackageGraph, live: &LiveSet) {
        unsafe {
            let (s, _) = self.0.get();
            s.number_keys(graph, live);
        }
    }

    fn attach_rank(&self, service: PackageId) -> u32 {
        crate::package::provider_rows::rank_of(service.0 as usize)
    }

    fn attach(&mut self, consumer: PackageId, services: &[PackageId]) -> Result<Step, Status> {
        unsafe {
            let (s, l) = self.0.get();
            let r = l.package_attach_walk(consumer, services, &s.flight, &mut s.payloads);
            s.track(consumer, r)
        }
    }

    fn detach(&mut self, consumer: PackageId, services: &[PackageId]) -> Step {
        unsafe {
            let (s, l) = self.0.get();
            l.package_detach_walk(consumer, services, &mut s.payloads)
        }
    }

    fn can_stop(&mut self, package: PackageId) -> Result<(), Status> {
        if package.0 as usize >= dkrt_abi::PROVIDER_BASE {
            // a service answers for itself: `E_BUSY` is work in flight, which the live job asks again (a service that adopted no answer says OK)
            return match ServiceCopy::of(package.0 as usize).map_or(OK, |c| unsafe { c.can_stop() })
            {
                OK => Ok(()),
                status => Err(status),
            };
        }
        match unsafe { services().can_detach() } {
            OK => Ok(()),
            status => Err(status),
        }
    }

    fn can_leave(&mut self, package: PackageId) -> bool {
        let rec = package.0 as usize;
        // a SETTINGS page of the file points into its code, so it stays; the port file has no row and stays
        rec >= dkrt_abi::PROVIDER_BASE
            && !unsafe { crate::package::records::menus_held(rec) }
            && ServiceCopy::of(rec).is_some_and(|c| unsafe { c.can_leave() })
    }

    fn export_state(&mut self, package: PackageId) {
        unsafe {
            let (s, _) = self.0.get();
            if let Some(copy) = ServiceCopy::of(package.0 as usize) {
                s.carried.export(package.0 as usize, &copy);
            }
        }
    }

    fn import_state(&mut self, package: PackageId) -> Result<(), Status> {
        unsafe {
            let (s, l) = self.0.get();
            let Some(copy) = ServiceCopy::of(package.0 as usize) else {
                return Ok(());
            };
            let (status, outcome) = s.carried.import(package.0 as usize, &copy);
            super::trace::emit_state(l.op(), copy.name(), &outcome);
            if status == OK {
                Ok(())
            } else {
                Err(status)
            }
        }
    }

    fn start_dsp(&mut self, package: PackageId) -> bool {
        unsafe {
            let (s, l) = self.0.get();
            let rec = package.0 as usize;
            if !s.dsp_wanted[rec] {
                return false;
            }
            s.dsp_wanted[rec] = false;
            l.package_start_dsp(package);
            true
        }
    }

    fn vacate(&mut self, package: PackageId) {
        // every way a module's rows go passes here, also the take-downs that ask no `can_stop` first (a failed DSP part): the services let go of what they hold
        // of them for another task before the rows are vacated; `quiet` waits for that task
        let _ = let_go(package);
        if let Some(t) = crate::package::tables::get() {
            // a module's rows are free at once, a service's wait out the table's grace (`PlatformTables::remove_owner`)
            t.vacate(package, package.0 as usize >= dkrt_abi::REC_CEIL);
        }
    }

    fn quiet(&mut self, package: PackageId) -> Quiet {
        // another task is still inside a module's rows: the manager's bound holds a take-down that stays here
        if let_go(package).is_pending() {
            return Quiet::Wait;
        }
        let Some(t) = crate::package::tables::get() else {
            return Quiet::Yes;
        };
        let q = t.quiet(package);
        if q == Quiet::Stuck {
            // the manager retains the memory and the id may name another package: the stuck rows forget it
            t.abandon(package);
        }
        q
    }

    fn stop(&mut self, package: PackageId) -> Step {
        // A service answers once more, through its owner's gate: busy while a call is inside it (its own work ended before its tick stopped, `PackageManager`'s way
        // out). `fini` would skip `Provider::stop` under a call and the memory would go, so the package stays in `Stopping`, and is held at the bound.
        if package.0 as usize >= dkrt_abi::PROVIDER_BASE && self.can_stop(package).is_err() {
            return Step::Pending;
        }
        let stopped = unsafe { self.0.get().1.package_stop(package) == OK };
        if stopped {
            Step::Done
        } else {
            Step::Pending
        }
    }
}
