use super::carried_state::CarriedState;
use super::pool_sheet::PoolSheet;
use super::{RtColdFire, RtInstallers, RtLinker, RtPackageCode, RtPackageMemory, RtSharc};
use crate::package::admission::Admission;
use crate::package::loader::discover::PATH_CAP;
use crate::package::loader::package::{Entries, Flight};
use crate::package::loader::PayloadWalk;
use crate::package::loader::{Images, Loader, Registry};
use crate::package::records::Refusal;
use core::ptr::addr_of_mut;
use dkrt_abi::module::LOG_NAME;
use dkrt_abi::package::PackageId;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::plan::{Reason, Verdict};
use dkrt_abi::provider::Status;
use dkrt_abi::{PROVIDER_BASE, REC_CEIL, REC_MAX};
use dkrt_lifecycle::{Installers, LiveSet, PackageGraph};
use dkrt_sdk::{BOOT_ROWS, NEEDS_LEN, PROVIDER_MAX};

/// What a refused service file left for the report of the boot: the name of the missing module, the log's items and the header's name, as the loader held them when the step
/// failed (the next package overwrites them). A module's part (the missing module) is in `Session::refusals`.
#[derive(Clone, Copy)]
pub struct Outcome {
    pub missing: [u8; NEEDS_LEN],
    /// The log words of a refused provider: the item that the declarations and the table do not both hold (its tag, its first word), and the name hash that the port file did not list.
    pub decl_diff: (u32, u32),
    pub import_hash: u32,
    pub name: [u8; LOG_NAME],
}

impl Outcome {
    pub const NONE: Outcome = Outcome {
        missing: [0; NEEDS_LEN],
        decl_diff: (0, 0),
        import_hash: 0,
        name: [0; LOG_NAME],
    };
}

/// The session of one package manager, what its seams share: the loader they drive, the file of the package that is being brought up (the staged bytes stay valid from its place to
/// its activation, because the manager brings packages up one at a time), the entries its start derived, and the paths of the selected modules.
///
/// The seams hold a pointer to this value: it must not move and must outlive the manager. The loader is a static of the UI task on the device and a local of the test.
pub struct Session<P: PackagePlatform, M: Images, R: Registry> {
    pub(super) loader: *mut Loader<P, M, R>,
    pub(super) flight: Flight,
    pub(super) entries: Entries,
    /// The package `entries` are of.
    pub(super) entries_of: Option<PackageId>,
    /// The store path of the module at each selection index (NUL terminated, valid while the seams live; null: none).
    pub(super) modules: [*const u8; dkrt_abi::REC_CEIL],
    /// The paths a closure reload keeps for the consumers it takes down (`keep_path`): a module's own path is in its record, which goes with its block.
    own_paths: [[u8; 64]; dkrt_abi::REC_CEIL],
    /// Where the attach walk of each package stands (the payloads of an attach that answered `Pending`).
    pub(super) payloads: PayloadWalk,
    /// The packages whose `stop` answered `E_BUSY`: `free` asks again.
    pub(super) stop_busy: [bool; REC_MAX],
    /// The packages whose memory `free` could not release (a file or I/O step of the record still runs).
    pub(super) retained: [bool; REC_MAX],
    /// The packages whose block stays placed until restart because their platform-table rows never settled (`PackageMemory::retain`).
    pub(super) kept: [bool; REC_MAX],
    /// The packages that are active and whose DSP part `start_dsp` has not started yet.
    pub(crate) dsp_wanted: [bool; REC_MAX],
    /// The rules of the core over the packages admitted so far (`Manifest::admit`): the boot's, or a live load's seeded from the live set.
    pub(super) admission: Admission,
    /// Whether admission admitted each package in this boot or live load.
    pub(super) admitted: [bool; REC_MAX],
    /// The boot's selection count, and whether the services were told which modules stay (once per boot, when every service has been tried: `RtPackageCode::services_up`).
    pub(super) boot_count: usize,
    pub(super) numbered: bool,
    /// What each module's refusal left (the rule of admission that refused it, the missing module of a refused import), for the verdict and the log of the boot report. The steps that
    /// refuse run before the module has a record, so this is where they write; the boot's pass after its report moves each refused module's into its image-less record
    /// (`take_refusal`), and a live load that fails leaves it here unread.
    pub(super) refusals: [Refusal; REC_CEIL],
    /// What each service file's last failed step left. A service file never has a record, and the boot report reads this after the failed file's block is freed, so this stays a column
    /// of the session.
    pub(super) provider_outcome: [Outcome; PROVIDER_MAX],
    /// The state a reload of a service carries to its next copy.
    pub(super) carried: CarriedState,
    /// The pools and claims of the header tables, as the manifest hands them to the ledger (`RtManifest::reread` fills it).
    pub(super) sheet: PoolSheet,
}

/// A pointer to a [`Session`], held by each seam.
pub(super) struct Handle<P: PackagePlatform, M: Images, R: Registry>(
    pub(super) *mut Session<P, M, R>,
);

impl<P: PackagePlatform, M: Images, R: Registry> Clone for Handle<P, M, R> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<P: PackagePlatform, M: Images, R: Registry> Copy for Handle<P, M, R> {}

impl<P: PackagePlatform, M: Images, R: Registry> Handle<P, M, R> {
    /// The shared state and the loader. The seams run on one task, one call at a time.
    pub(super) unsafe fn get<'a>(self) -> (&'a mut Session<P, M, R>, &'a mut Loader<P, M, R>) {
        let s = &mut *self.0;
        let l = &mut *s.loader;
        (s, l)
    }
}

impl<P: PackagePlatform, M: Images, R: Registry> Session<P, M, R> {
    /// The state for `loader`, with the store paths of the selected modules by selection index (`None`: no module there). By value, for host tests: the session is 4.4 KB, so the
    /// device builds it in place (`Session::init`).
    #[cfg(test)]
    pub fn new(
        loader: *mut Loader<P, M, R>,
        modules: [Option<*const u8>; dkrt_abi::REC_CEIL],
    ) -> Self {
        let mut at = core::mem::MaybeUninit::<Self>::uninit();
        unsafe {
            Self::init(at.as_mut_ptr(), loader);
            let mut s = at.assume_init();
            for (k, m) in modules.iter().enumerate() {
                s.modules[k] = m.unwrap_or(core::ptr::null());
            }
            s
        }
    }

    /// The state for `loader` at `out`, with no module path yet, written field by field from constants: no copy of it is on the stack.
    ///
    /// # Safety
    /// `out` is valid for writes of a session and stays where it is while the seams use it.
    pub unsafe fn init(out: *mut Self, loader: *mut Loader<P, M, R>) {
        const FLIGHT: Flight = Flight::new();
        const ENTRIES: Entries = Entries::new();
        const REFUSALS: [Refusal; REC_CEIL] = [Refusal::NONE; REC_CEIL];
        const OUTCOMES: [Outcome; PROVIDER_MAX] = [Outcome::NONE; PROVIDER_MAX];
        addr_of_mut!((*out).loader).write(loader);
        addr_of_mut!((*out).flight).write(FLIGHT);
        addr_of_mut!((*out).entries).write(ENTRIES);
        addr_of_mut!((*out).entries_of).write(None);
        addr_of_mut!((*out).modules).write([core::ptr::null(); dkrt_abi::REC_CEIL]);
        addr_of_mut!((*out).own_paths).write([[0; 64]; dkrt_abi::REC_CEIL]);
        addr_of_mut!((*out).payloads).write(PayloadWalk::new());
        addr_of_mut!((*out).stop_busy).write([false; REC_MAX]);
        addr_of_mut!((*out).retained).write([false; REC_MAX]);
        addr_of_mut!((*out).kept).write([false; REC_MAX]);
        addr_of_mut!((*out).dsp_wanted).write([false; REC_MAX]);
        addr_of_mut!((*out).admission).write(Admission::new());
        addr_of_mut!((*out).admitted).write([false; REC_MAX]);
        addr_of_mut!((*out).boot_count).write(0);
        addr_of_mut!((*out).numbered).write(true);
        addr_of_mut!((*out).refusals).write(REFUSALS);
        addr_of_mut!((*out).provider_outcome).write(OUTCOMES);
        addr_of_mut!((*out).carried).write(CarriedState::NEW);
        PoolSheet::init(addr_of_mut!((*out).sheet));
    }

    /// The placer, linker, host and installers of one manager (the manifest is built beside them, `RtManifest::of`).
    pub fn seams(
        &mut self,
    ) -> (
        RtPackageMemory<P, M, R>,
        RtLinker<P, M, R>,
        RtInstallers<P, M, R>,
        RtPackageCode<P, M, R>,
    ) {
        let h = Handle(self as *mut Self);
        (
            RtPackageMemory::new(h),
            RtLinker::new(h),
            Installers::new(RtColdFire::new(h), RtSharc::new(h)),
            RtPackageCode::new(h),
        )
    }

    /// Keep what the loader holds about the step of `package` that just failed, for its report, and pass the result on.
    pub(super) unsafe fn track<T>(
        &mut self,
        package: PackageId,
        r: Result<T, i32>,
    ) -> Result<T, i32> {
        if r.is_err() {
            let d = (*self.loader).failure_detail();
            let rec = package.0 as usize;
            if rec < PROVIDER_BASE {
                self.refusals[rec] = self.refusals[rec].with_missing(d.missing);
            } else {
                self.provider_outcome[rec - PROVIDER_BASE] = Outcome {
                    missing: d.missing,
                    decl_diff: d.decl_diff,
                    import_hash: d.import_hash,
                    name: d.name,
                };
            }
        }
        r
    }

    /// What the last failed step of service file `package` left (`Outcome::NONE` for a module, whose detail is `missing_of`).
    pub(super) fn provider_outcome(&self, package: PackageId) -> Outcome {
        (package.0 as usize)
            .checked_sub(PROVIDER_BASE)
            .and_then(|j| self.provider_outcome.get(j))
            .copied()
            .unwrap_or(Outcome::NONE)
    }

    /// The name of the module that the last refused import of module `rec` needed (empty: none).
    pub(super) fn missing_of(&self, rec: usize) -> [u8; NEEDS_LEN] {
        self.refusals
            .get(rec)
            .map_or([0; NEEDS_LEN], |r| r.missing())
    }

    /// Forget what the earlier attempts of `package` left: its refusal (module) or outcome (service file).
    pub(super) fn clear_refusal(&mut self, package: PackageId) {
        let rec = package.0 as usize;
        if rec < PROVIDER_BASE {
            self.refusals[rec] = Refusal::NONE;
        } else if let Some(o) = self.provider_outcome.get_mut(rec - PROVIDER_BASE) {
            *o = Outcome::NONE;
        }
    }

    /// The start of a boot of `count` modules: the admission starts with nothing admitted, and no service has been told which modules stay.
    pub(crate) fn begin_boot(&mut self, count: usize) {
        self.admission = Admission::new();
        for r in self.refusals.iter_mut() {
            *r = r.with_reason(None);
        }
        self.admitted = [false; REC_MAX];
        self.boot_count = count;
        self.numbered = false;
    }

    /// Why admission refused module `package` (`None`: it did not, or it is a service file, whose refusal has no verdict).
    pub(crate) fn reason(&self, package: PackageId) -> Option<Reason> {
        self.refusals
            .get(package.0 as usize)
            .and_then(|r| r.reason())
    }

    /// The rules of the core about `package` (`Manifest::admit`). A refusal keeps its reason for the boot record and answers with its load status.
    pub(super) unsafe fn admit(&mut self, package: PackageId) -> Result<(), Status> {
        let rec = package.0 as usize;
        match (*self.loader).admit_package(&mut self.admission, package) {
            Verdict::Accepted => {
                self.admitted[rec] = true;
                Ok(())
            }
            Verdict::Refused(why) => {
                if let Some(r) = self.refusals.get_mut(rec) {
                    *r = r.with_reason(Some(why));
                }
                Err(why.code())
            }
        }
    }

    /// Tell the services which modules of the boot stay, once, when every service has been tried: a module stays when admission admitted it and every service it needs is up.
    /// A refused module takes no number from a service.
    pub(super) unsafe fn number_keys(&mut self, graph: &PackageGraph, live: &LiveSet) {
        if self.numbered {
            // after the boot only a reload asks again: the services that came back know no number, and their sticky maps give the same ones
            (*self.loader).settle_accepted();
            return;
        }
        self.numbered = true;
        let mut stays = [false; BOOT_ROWS];
        let mut k = 0;
        while k < self.boot_count.min(dkrt_abi::REC_CEIL) {
            let id = PackageId(k as u8);
            stays[k] = self.admitted[k] && graph.services_of(id).all(|s| live.contains(s));
            k += 1;
        }
        (*self.loader).number_boot_keys(&stays, self.boot_count);
    }

    /// The memory of `package` after its stop, as the manager's take-down frees it: kept when the stop answered busy (it ran the DSP's invalidation, which must not be asked again in the
    /// same pass: the live job's retry, `retry_retained`, runs the stop once more), else released.
    pub(super) unsafe fn free_after_stop(&mut self, package: PackageId) {
        let rec = package.0 as usize;
        self.retained[rec] = self.stop_busy[rec] || !(*self.loader).package_free(package);
    }

    /// Try again to release the memory of `package` when it is still held. Whether it is held after that.
    pub(super) unsafe fn retry_retained(&mut self, package: PackageId) -> bool {
        if self.retained(package) {
            self.retry_free(package);
        }
        self.retained(package)
    }

    /// `retry_retained` for every service file's record. Whether any of them is still held.
    pub(super) unsafe fn retry_retained_services(&mut self) -> bool {
        let mut held = false;
        for rec in PROVIDER_BASE..REC_MAX {
            held |= self.retry_retained(PackageId(rec as u8));
        }
        held
    }

    /// Run `free` of `package` again: a `stop` that answered busy and a record that could not be released are tried once more.
    unsafe fn retry_free(&mut self, package: PackageId) {
        let l = &mut *self.loader;
        let rec = package.0 as usize;
        if self.stop_busy[rec] {
            self.stop_busy[rec] = l.package_stop(package) != dkrt_sdk::OK;
        }
        self.retained[rec] = self.stop_busy[rec] || !l.package_free(package);
    }

    /// Whether the block of `package` stays placed until restart (its rows are stuck).
    pub fn kept(&self, package: PackageId) -> bool {
        self.kept[package.0 as usize]
    }

    /// Whether the memory of `package` is still held after its `free`.
    pub fn retained(&self, package: PackageId) -> bool {
        self.retained[package.0 as usize]
    }

    /// Keep a copy of the store path `path` for module `rec` (it lies in the module's record, which is gone once the module is taken down) and make it the module's path.
    pub(super) fn keep_path(&mut self, rec: usize, path: &[u8; 64]) {
        self.own_paths[rec] = *path;
        self.modules[rec] = self.own_paths[rec].as_ptr();
    }

    /// The path of `package` into `buf` (NUL terminated) and a pointer to it: the module's selection path, or the provider the search found.
    pub(super) unsafe fn path_of(
        &self,
        package: PackageId,
        buf: &mut [u8; PATH_CAP + 1],
    ) -> Option<*const u8> {
        let rec = package.0 as usize;
        if rec < dkrt_abi::PROVIDER_BASE {
            let p = self.modules[rec];
            return if p.is_null() { None } else { Some(p) };
        }
        if (*self.loader).provider_path(package, buf) {
            Some(buf.as_ptr())
        } else {
            None
        }
    }
}
