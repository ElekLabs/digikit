use super::platform_set::PlatformSet;
use super::pool_sheet::PoolSheet;
use super::session::Session;
use crate::package::loader::{Images, Registry};
use dkrt_abi::package::PackageId;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::plan::table_pool;
use dkrt_abi::provider::Status;
use dkrt_abi::REC_MAX;
use dkrt_fit::ledger::{ResourceDecl, Want};
use dkrt_lifecycle::{Api, Entry, Manifest};

/// The header tables of the selected packages and of the services they need, as the loader keeps them: the module at each selection index (`Loader::capture`), the
/// provider the search found (`discover::find`). The tables stay where the loader holds them; the manifest holds views of them, so the loader's tables must not change while
/// the manager lives. The core's APIs are the platform set of the image (`PlatformSet`): the runtime floor, the services built in and the platform modules the image lists.
///
/// The pools and claims are those of the header tables (`PoolSheet`): the pools a service adds, a platform pool for each hook site and slot a package takes, the core pools of the
/// device, and the claims of a `USES` item on a pool a package or the core declares. `admit` is the rules of the core (`admission.rs`) over the loader's tables. The entries of a package are those its start derived (`Session`), and are valid
/// from the start of that package to the start of the next, which is when the manager installs them.
pub struct RtManifest<P: PackagePlatform, M: Images, R: Registry> {
    shared: *mut Session<P, M, R>,
    views: [(PackageId, &'static [u8]); REC_MAX],
    n: usize,
    core: PlatformSet,
}

/// The table of a module that has none the shared parser accepts (a file that is missing, torn or of the old format): no needs, nothing provided. Such a module is still a node of the
/// graph, so the manager places it and the loader's own checks refuse it with the code they always gave.
fn empty_table() -> &'static [u8] {
    static mut EMPTY: [u8; 64] = [0; 64];
    static mut LEN: usize = 0;
    unsafe {
        let buf = &mut *core::ptr::addr_of_mut!(EMPTY);
        if *core::ptr::addr_of!(LEN) == 0 {
            *core::ptr::addr_of_mut!(LEN) =
                dkheader::write_table(&dkheader::Table::default(), buf).unwrap_or(0);
        }
        &buf[..*core::ptr::addr_of!(LEN)]
    }
}

impl<P: PackagePlatform, M: Images, R: Registry> RtManifest<P, M, R> {
    /// The manifest of the first `modules` selection indices and the providers of the search, over the loader of `shared`.
    ///
    /// # Safety
    /// `shared` and its loader outlive the manifest, and the loader's kept tables do not change while it lives.
    pub unsafe fn of(shared: *mut Session<P, M, R>, modules: usize) -> Self {
        let platform_set = (*(*shared).loader).platform_set();
        let mut m = RtManifest {
            shared,
            views: [(PackageId(0), &[]); REC_MAX],
            n: 0,
            core: platform_set,
        };
        m.reread(modules);
        m
    }

    /// Read the loader's kept tables again (a file was added or replaced since): the first `modules` selection indices and the providers of the search. A table that the shared
    /// parser does not accept (or none) is the empty table, for a module and for a provider alike, so that one bad file does not refuse the whole graph: its package is a node that
    /// needs nothing and provides nothing, so it is accepted by the graph and the loader's own checks refuse its file; it never meets a need.
    ///
    /// # Safety
    /// As for [`RtManifest::of`].
    pub unsafe fn reread(&mut self, modules: usize) {
        let l = &*(*self.shared).loader;
        let empty = empty_table();
        let mut n = 0;
        let mut add = |id: usize| {
            let table = match l.package_table(PackageId(id as u8)) {
                Some(t) if dkheader::PackageHeader::parse(t).is_ok() => t,
                _ => empty,
            };
            // a view of the loader's own array (or of the empty table), which outlives the manifest
            self.views[n] = (
                PackageId(id as u8),
                core::slice::from_raw_parts(table.as_ptr(), table.len()),
            );
            n += 1;
        };
        for k in 0..modules.min(dkrt_abi::REC_CEIL) {
            add(k);
        }
        for j in 0..l.provider_count() {
            add(dkrt_abi::PROVIDER_BASE + j);
        }
        self.n = n;
        // the pools and claims of the tables, in the session's sheet (written in place)
        (*self.shared).sheet.fill(
            &self.views[..n],
            l.device_id(),
            dkrt_sdk::ARENA_BYTES as u32,
            l.dsp_headroom(),
            // a `table:` limit is the capacity of the table the image binds (the platform tells it: the boot has bound the descriptors by the time a manifest is read)
            &|name| l.table_capacity(name),
        );
    }
}

impl<P: PackagePlatform, M: Images, R: Registry> RtManifest<P, M, R> {
    /// Count the arena `blocks` (bytes of each: the settle block, the load scratch) as an arena claim of package `id` from the next `reread` on, until `return_scratch`.
    pub fn lend_scratch(&mut self, id: PackageId, blocks: &[u32]) {
        // SAFETY: the session outlives the manifest (`RtManifest::of`)
        unsafe { (*self.shared).sheet.lend_scratch(id, blocks) }
    }

    /// Forget the load scratch `lend_scratch` named.
    pub fn return_scratch(&mut self) {
        // SAFETY: as in `lend_scratch`
        unsafe { (*self.shared).sheet.return_scratch() }
    }

    /// The owners the hook site of the platform pool `name` takes: the port file's policy of the site (`Found::site_owners`), one for every other pool.
    fn site_owners(&self, name: u32) -> u32 {
        // SAFETY: the session and its loader outlive the manifest (`RtManifest::of`)
        unsafe { (*(*self.shared).loader).site_owners(name) }
    }

    fn sheet(&self) -> &PoolSheet {
        // SAFETY: the session outlives the manifest (`RtManifest::of`)
        unsafe { &(*self.shared).sheet }
    }
}

impl<P: PackagePlatform, M: Images, R: Registry> Manifest for RtManifest<P, M, R> {
    fn tables(&self) -> &[(PackageId, &[u8])] {
        &self.views[..self.n]
    }

    fn core_apis(&self) -> &[Api] {
        self.core.apis()
    }

    fn core_resources(&self) -> &[ResourceDecl] {
        self.sheet().core()
    }

    fn resources(&self, package: PackageId) -> &[ResourceDecl] {
        self.sheet().resources(package)
    }

    fn limit_from_init(&self, package: PackageId, name: u32) -> bool {
        self.views
            .get(..self.n)
            .and_then(|v| v.iter().find(|(id, _)| *id == package))
            .and_then(|(_, bytes)| dkheader::PackageHeader::parse(bytes).ok())
            .is_some_and(|keys| {
                keys.resources()
                    .any(|r| r.name == name && r.limit_src == dkheader::limit_src::INIT)
            })
    }

    fn platform_claims(&self, package: PackageId) -> &[Want] {
        self.sheet().platform_claims(package)
    }

    /// The rows of the descriptor for the pool of a platform table (`table.<name>`); for a hook site, the owners its port entry allows (`RelayPolicy::owners`: a chain or all relay site takes
    /// many, every other site one); one for a slot.
    fn platform_capacity(&self, name: u32) -> u32 {
        crate::package::tables::get()
            .and_then(|t| {
                t.tables()
                    .report()
                    .find(|r| table_pool(r.name) == name)
                    .map(|r| u32::from(r.capacity))
            })
            .unwrap_or_else(|| self.site_owners(name))
    }

    fn wants(&self, package: PackageId) -> &[Want] {
        self.sheet().wants(package)
    }

    fn entries(&self, package: PackageId) -> &[Entry] {
        let s = unsafe { &*self.shared };
        if s.entries_of == Some(package) {
            s.entries.as_slice()
        } else {
            &[]
        }
    }

    fn admit(&mut self, package: PackageId) -> Result<(), Status> {
        // more pools or claims than the ledger's budget holds: the package is refused, never planned with part of them
        if self.sheet().is_full(package) {
            return Err(dkrt_sdk::E_PLAN_FIT);
        }
        unsafe { (*self.shared).admit(package) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::lifecycle::code_of;
    use crate::package::loader::discover::is_runtime_service;
    use crate::test_lock::LOCK;
    use dkheader::{name_hash, write_table, Need, Table};
    use dkrt_lifecycle::{LifecycleError, LiveSet, PackageGraph};
    use dkrt_sdk::{E_CONTRACT, E_MISSING};
    use std::vec;
    use std::vec::Vec;

    fn needing(service: &str, min_version: u32, hard: bool) -> Vec<u8> {
        let needs = [Need {
            service: name_hash(service),
            min_version,
            hard,
        }];
        let mut b = vec![0u8; 64];
        let n = write_table(
            &Table {
                needs: &needs,
                ..Table::default()
            },
            &mut b,
        )
        .unwrap();
        b.truncate(n);
        b
    }

    /// The code of the refusal of a module that has the one need, in a graph of the core's APIs and nothing else (`None`: it comes up).
    fn refused_with(
        core: &PlatformSet,
        service: &str,
        min_version: u32,
        hard: bool,
    ) -> Option<i32> {
        let table = needing(service, min_version, hard);
        let g =
            PackageGraph::from_tables(&[(PackageId(0), table.as_slice())], core.apis()).unwrap();
        g.bring_up_order(&[PackageId(0)], &LiveSet::new())
            .err()
            .map(|e| code_of(&LifecycleError::Graph(e)))
    }

    #[test]
    fn a_service_file_or_a_loaded_row_is_never_the_cores_and_the_runtime_floor_follows_the_old_rule(
    ) {
        let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        // `machines` is a loaded row in the host tests, as it is a `.dks` on the device
        crate::package::provider_rows::test_machines();
        let core = PlatformSet::runtime();
        let has = |n: &str| core.apis().iter().any(|a| a.name() == name_hash(n));
        assert!(has("runtime") && has("ui"));
        // `fx` has handle types in the SDK, but a `.dks` provides it: a need of it needs the provider, whatever the table of the runtime holds
        assert!(!has("fx"));
        assert_eq!(refused_with(&core, "fx", 0, true), Some(E_MISSING));
        // a loaded service row is no API of the core: a need of it is not met without its provider
        let rows = crate::package::handlers::services();
        assert!(rows
            .rows
            .iter()
            .any(|r| r.name() == dkheader::name_hash("machines")));
        assert!(!has("machines"));
        assert_eq!(refused_with(&core, "machines", 0, true), Some(E_MISSING));
        // the one rule of the core's names: the boot's search and the admission ask `is_runtime_service`, the graph asks these APIs
        for name in ["runtime", "ui", "fx", "machines", "nothing-like-it"] {
            assert_eq!(is_runtime_service(name_hash(name)), has(name), "{name}");
        }
        // the floor: a need of 0 or of an older runtime is met, a newer one refuses the module (`E_CONTRACT`) when hard and nothing when soft
        let v = dkrt_sdk::RUNTIME_VERSION;
        assert_eq!(refused_with(&core, "runtime", 0, true), None);
        assert_eq!(refused_with(&core, "runtime", v, true), None);
        assert_eq!(
            refused_with(&core, "runtime", v + 1, true),
            Some(E_CONTRACT)
        );
        assert_eq!(refused_with(&core, "runtime", v + 1, false), None);
    }
}
