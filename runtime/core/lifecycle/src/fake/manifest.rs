use super::Probe;
use crate::install::Entry;
use crate::{Api, Manifest, PackageId};
use dkheader::{name_hash, write_table, Group, KindDecl, Need as KNeed, Pair, Table};
use dkrt_abi::provider::Status;
use dkrt_fit::ledger::{Aggregate, Owner, OwnerId, PoolKey, ResourceDecl, Want};
use std::vec;
use std::vec::Vec;

/// A package in a line: `Pkg::service(1, "ref", V1).resource("slots", 4)`, `Pkg::module(2).needs("ref", V1).wants(1, "slots", 2)`.
#[derive(Clone)]
pub struct Pkg {
    pub(super) id: PackageId,
    provides: Option<(&'static str, u32)>,
    needs: Vec<(&'static str, u32, bool)>,
    /// The record kinds this package declares (`KINDS`) and the kinds it has keys for (`KEYS`).
    owns: Vec<u32>,
    emits: Vec<(&'static str, u32)>,
    pub(super) resources: Vec<ResourceDecl>,
    /// The names of the pools of `resources` whose limit is the service's to give at `start`.
    pub(super) init: Vec<u32>,
    /// The claims on platform pools (`takes`, `shares`) and the capacity of each pool.
    platform: Vec<(Want, u32)>,
    wants: Vec<Want>,
    pub(super) dsp: bool,
    pub(super) rank: Option<u32>,
}

impl Pkg {
    pub fn module(id: u8) -> Pkg {
        Pkg {
            id: PackageId(id),
            provides: None,
            needs: Vec::new(),
            owns: Vec::new(),
            emits: Vec::new(),
            resources: Vec::new(),
            init: Vec::new(),
            platform: Vec::new(),
            wants: Vec::new(),
            dsp: false,
            rank: None,
        }
    }

    /// A service of this name and packed version.
    pub fn service(id: u8, name: &'static str, version: u32) -> Pkg {
        Pkg {
            provides: Some((name, version)),
            ..Pkg::module(id)
        }
    }

    /// A hard need.
    pub fn needs(mut self, service: &'static str, min_version: u32) -> Pkg {
        self.needs.push((service, min_version, true));
        self
    }

    /// A soft need: the package loads without the service.
    pub fn soft_needs(mut self, service: &'static str, min_version: u32) -> Pkg {
        self.needs.push((service, min_version, false));
        self
    }

    /// This package declares record kind `kind`.
    pub fn owns_kind(mut self, kind: u32) -> Pkg {
        self.owns.push(kind);
        self
    }

    /// This package has keys for local record kind `kind` of `service`.
    pub fn emits_kind(mut self, service: &'static str, kind: u32) -> Pkg {
        self.emits.push((service, kind));
        self
    }

    /// This service's callbacks run at `rank` (the host's `attach_rank`; the package id when unset).
    pub fn with_rank(mut self, rank: u32) -> Pkg {
        self.rank = Some(rank);
        self
    }

    /// This package has a DSP part: its host's `start_dsp` answers `true`.
    pub fn with_dsp(mut self) -> Pkg {
        self.dsp = true;
        self
    }

    /// A pool this package declares, summed, with this limit.
    pub fn resource(mut self, name: &str, limit: u32) -> Pkg {
        self.resources
            .push(ResourceDecl::new(name_hash(name), limit, Aggregate::Sum));
        self
    }

    /// A pool this package declares, summed, whose limit the service gives at `start`: its `start` declares it, and only its name is compared.
    pub fn init_resource(mut self, name: &str, limit: u32) -> Pkg {
        self.init.push(name_hash(name));
        self.resource(name, limit)
    }

    /// This package takes the hook site or slot `name`: a platform pool of capacity 1 (declared when the first package names it) that it claims.
    pub fn takes(self, name: &str) -> Pkg {
        self.shares(name, 1, 1)
    }

    /// This package claims `units` of the platform pool `name` (a table) of `capacity` rows, which several packages may share.
    pub fn shares(mut self, name: &str, capacity: u32, units: u32) -> Pkg {
        let key = PoolKey::new(Owner::Core, name_hash(name));
        self.platform.push((Want::new(key, units), capacity));
        self
    }

    /// This package claims `units` of the pool `name` that package `owner` declares.
    pub fn wants(mut self, owner: u8, name: &str, units: u32) -> Pkg {
        let key = PoolKey::new(Owner::Package(OwnerId(owner)), name_hash(name));
        self.wants.push(Want::new(key, units));
        self
    }
}

/// The header tables, pools, wants and entries of a list of [`Pkg`].
pub struct FakeManifest {
    tables: Vec<(PackageId, &'static [u8])>,
    resources: Vec<(PackageId, Vec<ResourceDecl>)>,
    init: Vec<(PackageId, Vec<u32>)>,
    /// The wants of each package, the claims on platform pools first, and how many of them those are.
    wants: Vec<(PackageId, Vec<Want>, usize)>,
    capacities: Vec<(u32, u32)>,
    probe: Option<Probe>,
}

impl FakeManifest {
    pub fn new(pkgs: &[Pkg]) -> FakeManifest {
        let mut m = FakeManifest {
            tables: Vec::new(),
            resources: Vec::new(),
            init: Vec::new(),
            wants: Vec::new(),
            capacities: Vec::new(),
            probe: None,
        };
        for p in pkgs {
            // a test fake: the bytes live as long as the test process
            let bytes: &'static [u8] = vec::Vec::leak(table_of(p));
            m.tables.push((p.id, bytes));
            m.resources.push((p.id, p.resources.clone()));
            m.init.push((p.id, p.init.clone()));
            m.put_wants(p);
        }
        m
    }
}

impl FakeManifest {
    fn put_wants(&mut self, p: &Pkg) {
        let mut all: Vec<Want> = p.platform.iter().map(|(w, _)| *w).collect();
        all.extend(p.wants.iter().copied());
        for (w, capacity) in &p.platform {
            self.capacities.retain(|(n, _)| *n != w.pool().name());
            self.capacities.push((w.pool().name(), *capacity));
        }
        self.wants.push((p.id, all, p.platform.len()));
    }

    /// `admit` records into `probe` (`SeamCall::Admit`) and fails as the probe's faults say.
    pub fn with_probe(mut self, probe: Probe) -> FakeManifest {
        self.probe = Some(probe);
        self
    }

    /// `pkg` joins the manifest, or replaces the package of its id (a file that was added or replaced since the manager read the tables).
    pub fn put(&mut self, pkg: &Pkg) {
        let bytes: &'static [u8] = vec::Vec::leak(table_of(pkg));
        self.tables.retain(|(id, _)| *id != pkg.id);
        self.tables.push((pkg.id, bytes));
        self.resources.retain(|(id, _)| *id != pkg.id);
        self.resources.push((pkg.id, pkg.resources.clone()));
        self.init.retain(|(id, _)| *id != pkg.id);
        self.init.push((pkg.id, pkg.init.clone()));
        self.wants.retain(|(id, _, _)| *id != pkg.id);
        self.put_wants(pkg);
    }

    /// The pools and wants of `pkg` become those of the package of the same id (its header tables stay): a package whose next build claims differently.
    pub fn replace_claims(&mut self, pkg: &Pkg) {
        for (_, r) in self.resources.iter_mut().filter(|(id, _)| *id == pkg.id) {
            *r = pkg.resources.clone();
        }
        let n = pkg.platform.len();
        let mut all: Vec<Want> = pkg.platform.iter().map(|(w, _)| *w).collect();
        all.extend(pkg.wants.iter().copied());
        for (_, w, k) in self.wants.iter_mut().filter(|(id, _, _)| *id == pkg.id) {
            *w = all.clone();
            *k = n;
        }
    }
}

fn table_of(p: &Pkg) -> Vec<u8> {
    let provides: Vec<Pair> = p
        .provides
        .iter()
        .map(|(n, v)| Pair {
            a: name_hash(n),
            b: *v,
        })
        .collect();
    let needs: Vec<KNeed> = p
        .needs
        .iter()
        .map(|&(n, min, hard)| KNeed {
            service: name_hash(n),
            min_version: min,
            hard,
        })
        .collect();
    let kinds: Vec<KindDecl> = p
        .owns
        .iter()
        .map(|&kind| KindDecl {
            kind,
            len: 16,
            entry: 8,
        })
        .collect();
    let keys: Vec<Group> = p
        .emits
        .iter()
        .map(|&(service, kind)| Group {
            service: name_hash(service),
            kind,
            keys: &[5],
        })
        .collect();
    let t = Table {
        needs: &needs,
        provides: &provides,
        kinds: &kinds,
        groups: &keys,
        ..Table::default()
    };
    let mut out = vec![0u8; 512];
    let n = write_table(&t, &mut out).expect("a fake header table fits 512 bytes");
    out.truncate(n);
    out
}

impl Manifest for FakeManifest {
    fn tables(&self) -> &[(PackageId, &[u8])] {
        &self.tables
    }

    fn core_apis(&self) -> &[Api] {
        &[]
    }

    fn core_resources(&self) -> &[ResourceDecl] {
        &[]
    }

    fn resources(&self, package: PackageId) -> &[ResourceDecl] {
        self.resources
            .iter()
            .find(|(p, _)| *p == package)
            .map_or(&[], |(_, r)| r)
    }

    fn limit_from_init(&self, package: PackageId, name: u32) -> bool {
        self.init
            .iter()
            .any(|(p, names)| *p == package && names.contains(&name))
    }

    fn platform_claims(&self, package: PackageId) -> &[Want] {
        self.wants
            .iter()
            .find(|(p, _, _)| *p == package)
            .map_or(&[], |(_, w, n)| &w[..*n])
    }

    fn platform_capacity(&self, name: u32) -> u32 {
        self.capacities
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(1, |(_, c)| *c)
    }

    fn wants(&self, package: PackageId) -> &[Want] {
        self.wants
            .iter()
            .find(|(p, _, _)| *p == package)
            .map_or(&[], |(_, w, _)| w)
    }

    fn entries(&self, _package: PackageId) -> &[Entry] {
        &[]
    }

    fn admit(&mut self, package: PackageId) -> Result<(), Status> {
        match &self.probe {
            Some(probe) => probe.record_admit(package),
            None => Ok(()),
        }
    }
}
