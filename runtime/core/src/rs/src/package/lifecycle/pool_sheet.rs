//! The pools and the claims of the packages of a boot or a live load, as the ledger takes them, read from their header tables (docs/plans/extensibility.md sections 4 and 8).
//!
//! - **Service pools**: the `RESOURCES` items of a service file, owned by the package that provides the service. A number is the limit as packed; a limit from the device profile
//!   (`profile:<key>`, and the scale of a pool that counts a per-voice maximum) is the value of the key in the profile of the device (`dkrt_abi::profiles::limits`, generated from the device
//!   files); a limit from a platform table (`table:<name>`) is the capacity of the bound table of that name (`TableCapacity`, the image's descriptors; 0 when the image has no such
//!   table and the profile says 0 under its name). A name the image does not know (no such key or table) refuses the service; a limit from `init` is not known here, so such a pool is declared with limit 0 and refuses every claim until its source is read. A pool with no
//!   limit of its own packs `u32::MAX` and is bounded by the pool it draws from.
//! - **Platform pools**: one of capacity 1 for each hook site and each slot a package takes, named by the site or slot hash (`dkrt_abi::plan::site_pool`, `slot_pool`); the package
//!   claims it, and the claims are the first of its wants (`platform_claims`). A second package that names the site is short, and the short names the first as the holder. The
//!   ledger declares such a pool when the first package that claims it is planned and retires it with its last claim.
//!   Rows of a shared platform table (`USES` items of owner `dkheader::TABLE_ROWS_OWNER`, from `[[service.uses]]`) are platform claims too: `units` rows of the pool `table.<name>`, whose
//!   capacity is the table's (`Manifest::platform_capacity`).
//! - **Core pools**: the module arena and the DSP time headroom of the device, declared once at boot (`dkrt_abi::plan::POOL_ARENA`, `POOL_DSP_COST`).
//! - **Claims**: a `USES` item is a claim on the pool (owner, name). It becomes a want only on a pool that a package of the sheet or the core declares; the ledger judges every want
//!   (`PackageManager::plan_fit`), and `admission.rs` keeps only the key rules. A claim on a service's pool that no package of the sheet declares is a want on a pool of
//!   `Owner::Absent`: it never fits, so the module is refused and the refusal names the service and the pool. An unknown `core` name is skipped (the record block).
//!
//! The pools of the services are stored in `OWN_MAX` places and the claims (platform claims first) in `MAX_CLAIMS`; a package whose pools or claims do not fit is marked full and
//! refused. The sheet is part of the session, in the runtime package's bss, so each array is as small as the budget of the ledger allows.
use core::ptr::addr_of_mut;
use dkheader::{
    aggregate, hook_for_device, limit_src, scale_src, slot_for_device, PackageHeader,
    TABLE_ROWS_OWNER,
};
use dkrt_abi::package::PackageId;
use dkrt_abi::plan::{site_pool, slot_pool, table_pool, CORE, POOL_ARENA, POOL_DSP_COST};
use dkrt_abi::REC_MAX;
use dkrt_fit::ledger::{
    Aggregate, Owner, OwnerId, PoolKey, ResourceDecl, Want, MAX_CLAIMS, MAX_POOLS,
};
use dkrt_fit::VoiceTerms;

/// The rows of the bound platform table named by a hash: what a `table:` limit reads (`None`: the image has no such table).
pub trait TableCapacity {
    fn capacity(&self, name: u32) -> Option<u32>;
}

/// No table is bound (a host test of a manifest that names none).
pub struct NoTables;

impl TableCapacity for NoTables {
    fn capacity(&self, _: u32) -> Option<u32> {
        None
    }
}

impl<F: Fn(u32) -> Option<u32>> TableCapacity for F {
    fn capacity(&self, name: u32) -> Option<u32> {
        self(name)
    }
}

/// The most pools the services of a boot add together (a budget value: the services of the repository declare about a third of it).
const OWN_MAX: usize = 16;
const _: () = assert!(OWN_MAX < 256 && MAX_CLAIMS <= u16::MAX as usize);

/// Where the items of one package are in the arrays of the sheet (`OWN_MAX` is below 256; the claims are counted in `u16`, as `MAX_CLAIMS` may reach past a byte).
#[derive(Clone, Copy, Default)]
struct Span {
    own_at: u8,
    own: u8,
    wants_at: u16,
    /// How many of its wants are claims on platform pools: the first ones.
    platform: u16,
    wants: u16,
    /// The package has more pools or claims than the sheet holds.
    full: bool,
    /// A pool of the package has a limit (or a scale) that this image does not know.
    unknown: bool,
}

/// The pools and claims of every package of the manifest.
pub struct PoolSheet {
    decls: [ResourceDecl; OWN_MAX],
    n_decls: usize,
    wants: [Want; MAX_CLAIMS],
    n_wants: usize,
    spans: [Span; REC_MAX],
    core: [ResourceDecl; 2],
    /// The arena blocks the load a verdict judges takes beside the file's own claim (the settle block and the scratch): (package, arena units of all of them), 0 for none
    /// (`lend_scratch`). It outlives `fill`.
    scratch: (u8, u32),
}

const NO_POOL: ResourceDecl = ResourceDecl::new(0, 0, Aggregate::Sum);
const NO_WANT: Want = Want::new(PoolKey::new(Owner::Core, 0), 0);

impl PoolSheet {
    /// An empty sheet at `out`, written slot by slot: a sheet is 4 KB, so no copy of it is on the stack.
    ///
    /// # Safety
    /// `out` is valid for writes of a sheet.
    pub unsafe fn init(out: *mut PoolSheet) {
        let decls = addr_of_mut!((*out).decls).cast::<ResourceDecl>();
        for i in 0..OWN_MAX {
            decls.add(i).write(NO_POOL);
        }
        let wants = addr_of_mut!((*out).wants).cast::<Want>();
        for i in 0..MAX_CLAIMS {
            wants.add(i).write(NO_WANT);
        }
        addr_of_mut!((*out).n_decls).write(0);
        addr_of_mut!((*out).n_wants).write(0);
        addr_of_mut!((*out).spans).write([Span::default(); REC_MAX]);
        addr_of_mut!((*out).core).write([NO_POOL; 2]);
        addr_of_mut!((*out).scratch).write((0, 0));
    }

    /// Count `bytes` of load scratch (`Records::scratch_bytes`) as an arena claim of package `id` in the next `fill`s, until `return_scratch`: the one load a verdict of the fit
    /// judges holds the block with its module block and record block, so the arena must have room for it too.
    pub fn lend_scratch(&mut self, id: PackageId, blocks: &[u32]) {
        // every block is taken on its own from the arena, so each pays its header (an empty one is no block)
        let units = blocks
            .iter()
            .filter(|&&bytes| bytes != 0)
            .fold(0u32, |sum, &bytes| {
                sum.saturating_add(dkheader::arena_block(bytes).unwrap_or(u32::MAX))
            });
        self.scratch = (id.0, units);
    }

    /// Forget the load scratch `lend_scratch` named.
    pub fn return_scratch(&mut self) {
        self.scratch = (0, 0);
    }

    /// A sheet of the packages `tables`, by value (host tests; the device fills the one of its session in place).
    #[cfg(test)]
    pub fn read(
        tables: &[(PackageId, &[u8])],
        device: u32,
        arena: u32,
        dsp_headroom: u32,
        tables_bound: &dyn TableCapacity,
    ) -> Box<PoolSheet> {
        let mut at = Box::<PoolSheet>::new_uninit();
        // SAFETY: `init` writes every field before the box is read
        let mut sheet = unsafe {
            PoolSheet::init(at.as_mut_ptr());
            at.assume_init()
        };
        sheet.fill(tables, device, arena, dsp_headroom, tables_bound);
        sheet
    }

    /// Reads the pools and claims of the packages `tables`, for the device with runtime id `device` (the hooks and slots of other devices are not this device's), with `arena`
    /// bytes of module arena and `dsp_headroom` instructions per block of DSP time, and `tables_bound` the platform tables of the image. What the sheet held is forgotten.
    pub fn fill(
        &mut self,
        tables: &[(PackageId, &[u8])],
        device: u32,
        arena: u32,
        dsp_headroom: u32,
        tables_bound: &dyn TableCapacity,
    ) {
        self.n_decls = 0;
        self.n_wants = 0;
        self.spans = [Span::default(); REC_MAX];
        self.core = [
            ResourceDecl::new(POOL_ARENA, arena, Aggregate::Sum),
            ResourceDecl::new(POOL_DSP_COST, dsp_headroom, Aggregate::Sum),
        ];
        let limits = dkrt_abi::profiles::limits(device);
        for &(id, bytes) in tables {
            if let Ok(keys) = PackageHeader::parse(bytes) {
                if (id.0 as usize) < REC_MAX {
                    self.add(id, &keys, device, limits, tables_bound, tables);
                }
            }
        }
    }

    fn add(
        &mut self,
        id: PackageId,
        keys: &PackageHeader,
        device: u32,
        limits: &[(u32, u32)],
        tables_bound: &dyn TableCapacity,
        tables: &[(PackageId, &[u8])],
    ) {
        let mut span = Span {
            own_at: self.n_decls as u8,
            wants_at: self.n_wants as u16,
            ..Span::default()
        };
        let me = Owner::Package(OwnerId(id.0));
        let mut r = 0;
        while let Some(pool) = keys.resource(r) {
            r += 1;
            // a name the image does not know is no 0: the package is refused (`is_unknown`)
            let limit = limit_of(&pool, limits, tables_bound);
            // a pool that draws from the DSP load is the voices': each voice costs the device's adapter and replaces a stock one
            let voice = if pool.draws_owner == CORE && pool.draws_name == POOL_DSP_COST {
                VoiceTerms::of_profile(limits)
            } else {
                VoiceTerms::NONE
            };
            let aggregate = aggregate_of(&pool, limits, voice);
            span.unknown |= limit.is_none() || aggregate.is_none();
            let mut decl = ResourceDecl::new(
                pool.name,
                limit.unwrap_or(0),
                aggregate.unwrap_or(Aggregate::Sum),
            );
            // why the limit is what it is and the menu's text for the pool: both ride in the file's header table
            decl = decl.with_limit_kind(pool.limit_kind);
            if let Some(label) = keys.labels().find(|l| l.name == pool.name) {
                decl = decl.with_label(label.text);
            }
            if pool.draws_owner != 0 || pool.draws_name != 0 {
                let owner = if pool.draws_owner == CORE {
                    Owner::Core
                } else {
                    me
                };
                decl = decl.drawing_from(PoolKey::new(owner, pool.draws_name));
            }
            if !self.push_decl(decl) {
                span.full = true;
            }
            span.own += 1;
        }
        // hooks and slots: a pool of one each, claimed
        let mut i = 0;
        while let Some((hash, entry, _)) = keys.words(dkheader::tag::HOOKS, i) {
            i += 1;
            if hook_for_device(entry, device) {
                span.full |= !self.take(&mut span, site_pool(hash), 1);
            }
        }
        let mut i = 0;
        while let Some((slot, flags, _)) = keys.words(dkheader::tag::SLOTS, i) {
            i += 1;
            if slot_for_device(flags, device) {
                span.full |= !self.take(&mut span, slot_pool(slot), 1);
            }
        }
        // rows of a shared platform table (`[[service.uses]]`): a claim on the pool `table.<name>`, after the hooks and slots and before the claims of the file
        for claim in keys.claims() {
            if claim.owner == TABLE_ROWS_OWNER {
                span.full |= !self.take(&mut span, table_pool(claim.resource), claim.count);
            }
        }
        // the claims on pools a package or the core declares
        for claim in keys.claims() {
            if claim.owner == TABLE_ROWS_OWNER {
                continue;
            }
            let Some(key) = self.pool_of(claim.owner, claim.resource, tables) else {
                continue;
            };
            let units = if key == PoolKey::new(Owner::Core, POOL_ARENA) {
                dkheader::arena_block(claim.count).unwrap_or(u32::MAX)
            } else {
                claim.count
            };
            span.full |= !self.push_want(Want::new(key, units));
            span.wants += 1;
        }
        // the load scratch of the load that is being judged: a block of its own in the arena, beside the file's claims
        if self.scratch.0 == id.0 && self.scratch.1 != 0 {
            span.full |= !self.push_want(Want::new(
                PoolKey::new(Owner::Core, POOL_ARENA),
                self.scratch.1,
            ));
            span.wants += 1;
        }
        self.spans[id.0 as usize] = span;
    }

    /// The claim of `units` on the platform pool `name` that the package takes (the pool is declared by the ledger, not stored here). Two hooks of one name are one claim.
    fn take(&mut self, span: &mut Span, name: u32, units: u32) -> bool {
        let key = PoolKey::new(Owner::Core, name);
        let from = span.wants_at as usize;
        if self.wants[from..self.n_wants]
            .iter()
            .any(|w| w.pool() == key)
        {
            return true;
        }
        span.platform += 1;
        span.wants += 1;
        self.push_want(Want::new(key, units))
    }

    /// The pool (owner, name) of a claim: the core pools by name (`None`: not one), a service's by the package that provides the service, `Owner::Absent` when none does.
    fn pool_of(&self, owner: u32, name: u32, tables: &[(PackageId, &[u8])]) -> Option<PoolKey> {
        if owner == CORE {
            return self
                .core
                .iter()
                .any(|d| d.name() == name)
                .then(|| PoolKey::new(Owner::Core, name));
        }
        for &(pid, bytes) in tables {
            let Ok(k) = PackageHeader::parse(bytes) else {
                continue;
            };
            let provides = k.provides().any(|(service, _)| service == owner);
            if provides && k.resources().any(|r| r.name == name) {
                return Some(PoolKey::new(Owner::Package(OwnerId(pid.0)), name));
            }
        }
        Some(PoolKey::new(Owner::absent(owner), name))
    }

    fn push_decl(&mut self, d: ResourceDecl) -> bool {
        if self.n_decls == OWN_MAX {
            return false;
        }
        self.decls[self.n_decls] = d;
        self.n_decls += 1;
        true
    }

    fn push_want(&mut self, w: Want) -> bool {
        if self.n_wants == MAX_CLAIMS {
            return false;
        }
        self.wants[self.n_wants] = w;
        self.n_wants += 1;
        true
    }

    /// The pools the core declares once, before any package.
    pub fn core(&self) -> &[ResourceDecl] {
        &self.core
    }

    fn span(&self, id: PackageId) -> Span {
        self.spans.get(id.0 as usize).copied().unwrap_or_default()
    }

    /// The pools the service `id` adds.
    pub fn resources(&self, id: PackageId) -> &[ResourceDecl] {
        let s = self.span(id);
        &self.decls[s.own_at as usize..s.own_at as usize + s.own as usize]
    }

    /// What `id` claims: the platform pools it takes first, then the pools of the services and of the core.
    pub fn wants(&self, id: PackageId) -> &[Want] {
        let s = self.span(id);
        &self.wants[s.wants_at as usize..s.wants_at as usize + s.wants as usize]
    }

    /// The claims of `id` on platform pools (the first of `wants`).
    pub fn platform_claims(&self, id: PackageId) -> &[Want] {
        let s = self.span(id);
        &self.wants[s.wants_at as usize..s.wants_at as usize + s.platform as usize]
    }

    /// Whether `id` has a pool whose number this image does not know (no such profile key or table): it is refused, not planned with a 0.
    pub fn is_unknown(&self, id: PackageId) -> bool {
        self.span(id).unknown
    }

    /// Whether `id` has more pools or claims than the sheet holds: it is refused, not planned with part of them.
    pub fn is_full(&self, id: PackageId) -> bool {
        self.span(id).full
    }
}

/// The value of the profile key whose `name_hash` is `key` in the device's `limits` (sorted by hash); `None` when the device has no such key.
fn profile_value(limits: &[(u32, u32)], key: u32) -> Option<u32> {
    limits
        .binary_search_by_key(&key, |&(k, _)| k)
        .ok()
        .map(|i| limits[i].1)
}

/// The limit of a pool as far as the header, the device profile and the bound tables say: the number packed, the profile's value of a `profile:` key,
/// the capacity of the bound table a `table:` limit names, `u32::MAX` for a pool bounded by its parent, 0 for a limit whose source is not read here.
/// `None`: the image does not know the name. A table of no rows is not bound, and its device's profile says 0 under the table's name: that is a 0, not an
/// unknown name.
fn limit_of(
    pool: &dkheader::Resource,
    limits: &[(u32, u32)],
    tables_bound: &dyn TableCapacity,
) -> Option<u32> {
    match pool.limit_src {
        limit_src::NUMBER => Some(pool.limit),
        limit_src::PROFILE => profile_value(limits, pool.limit),
        limit_src::TABLE => tables_bound
            .capacity(pool.limit)
            .or_else(|| profile_value(limits, pool.limit).filter(|&n| n == 0)),
        _ => Some(0),
    }
}

/// How the claims of a pool add up; `None` when the image does not know the name of its scale.
fn aggregate_of(
    pool: &dkheader::Resource,
    limits: &[(u32, u32)],
    voice: VoiceTerms,
) -> Option<Aggregate> {
    if pool.aggregate != aggregate::MAX {
        return Some(Aggregate::Sum);
    }
    let scale = match pool.scale_src {
        scale_src::NUMBER => pool.scale,
        scale_src::PROFILE => profile_value(limits, pool.scale)?,
        _ => 0,
    };
    let scale = scale.min(u32::from(u16::MAX)) as u16;
    Some(Aggregate::Max { scale, voice })
}

#[cfg(test)]
mod tests;
