//! The verdict of the boot planner (docs/plans/runtime-and-services.md R7), defined once: the planner (`plan.rs` of the runtime) returns one for each
//! module of the selection, and the loader refuses a module before it loads when it is `Refused`. R11 builds the module states (`state`) and their UI on this
//! type; it does not add another verdict.
use dkrt_sdk::*;

/// The owner hash of the core pools (`core.arena`, `core.dsp_cost`, ...): a `USES` item whose owner is this claims a core pool, and a refusal of a core pool names it as the service.
pub const CORE: u32 = dkheader::name_hash("core");
/// The core pools the runtime declares at boot (`name_hash` of the name after `core.`): the module arena (the record block a module keeps) and the DSP time headroom of the device
/// (the pool that the per-voice and per-effect cost pools of the services draw from).
pub const POOL_ARENA: u32 = dkheader::name_hash("arena");
pub const POOL_DSP_COST: u32 = dkheader::name_hash("dsp_cost");

/// The name of the platform pool of a hook site (`hash`: the hook's name hash in `HOOKS`): the hash XOR the hash of `site`, so a site and a slot of one name are two pools.
pub const fn site_pool(hash: u32) -> u32 {
    hash ^ dkheader::name_hash("site")
}

/// The hook name hash of the site pool `pool` (the inverse of [`site_pool`]).
pub const fn site_of_pool(pool: u32) -> u32 {
    pool ^ dkheader::name_hash("site")
}

/// The name of the platform pool of a slot a package fills (`hash`: its id in `SLOTS`).
pub const fn slot_pool(hash: u32) -> u32 {
    hash ^ dkheader::name_hash("slot")
}

/// The name of the platform pool of a platform table (`hash`: the table's name hash): its capacity in rows. A holder service claims it at load.
pub const fn table_pool(hash: u32) -> u32 {
    hash ^ dkheader::TABLE_ROWS_OWNER
}

/// The name hash of the core pool `services`: the places for service names that the runtime's own services hold. `Reason::Short` names it for a provider of a service the runtime has.
pub const POOL_SERVICES: u32 = dkheader::name_hash("services");

/// Why the planner refused a module. `code` is the load status the module's result shows (`LOADS`, the boot info).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A hard need names a service that needs a newer runtime than this one.
    NeedVersion,
    /// A hard need names a service (its name hash) that neither the runtime nor a provider that loaded provides.
    NeedMissing(u32),
    /// The header table gives keys for a local record kind (service hash, kind) that no service owns.
    UnownedKind(u32, u32),
    /// Another module of the selection has the same key (service hash, key) for a kind of the service.
    DuplicateKey(u32, u32),
    /// A pool of the ledger lacks what the package claims: (service hash, pool name hash). The service is the owner of a service pool, or the holder of a platform pool (a hook
    /// site, a slot or a table another service already holds): the service that has what the package lacks. `core` for a core pool.
    Short(u32, u32),
    /// The package claims a pool that no service of the boot declares: (service hash, pool name hash).
    NoPool(u32, u32),
}

impl Reason {
    /// The load status (`[load.status]`).
    pub fn code(&self) -> i32 {
        // if-let chains, not a `match`: a dense match becomes a PC-relative jump table, which is not ColdFire code
        if *self == Reason::NeedVersion {
            E_CONTRACT
        } else if matches!(*self, Reason::NeedMissing(_) | Reason::NoPool(..)) {
            E_MISSING
        } else if let Reason::UnownedKind(..) = *self {
            E_PLAN_KIND
        } else if let Reason::DuplicateKey(..) = *self {
            E_PLAN_KEY
        } else {
            E_PLAN_FIT
        }
    }
}

impl Reason {
    /// The two words `LOADS` v2 and `DkrtBootInfo.detail` carry for a refused module (`[load.state]`): the service and the kind (`UnownedKind`), the service hash (`NeedMissing`), the service
    /// and the key (`DuplicateKey`), the service and the pool name (`Short`, `NoPool`); zeros when the code says it all.
    pub fn detail(&self) -> [u32; 2] {
        if let Reason::UnownedKind(service, kind) = *self {
            [service, kind]
        } else if let Reason::NeedMissing(h) = *self {
            [h, 0]
        } else if let Reason::DuplicateKey(service, key) = *self {
            [service, key]
        } else if let Reason::Short(service, name) | Reason::NoPool(service, name) = *self {
            [service, name]
        } else {
            [0, 0]
        }
    }
}

/// The planner's answer for one module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Accepted,
    Refused(Reason),
}

impl Verdict {
    /// `OK` for an accepted module, else the reason's load status.
    pub fn result(&self) -> i32 {
        if let Verdict::Refused(r) = *self {
            r.code()
        } else {
            OK
        }
    }
    pub fn is_accepted(&self) -> bool {
        matches!(self, Verdict::Accepted)
    }
}

#[cfg(test)]
mod tests;
