//! Pools: who declares them, how their claims add up.

use crate::VoiceTerms;

/// The id of a pool owner or consumer: a package of the runtime (the same byte as `dkrt_abi::package::PackageId`; the lifecycle converts at its edge).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct OwnerId(pub u8);

/// Who declared a pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Core,
    Package(OwnerId),
    /// The service that no package provides with this pool, as the low byte of its name hash ([`Owner::absent`]). Nobody declares such a pool, so a want on it is short with
    /// nothing free. One byte keeps a pool key as small as a package's (the ledger and the sheet hold hundreds); who reports the refusal reads the whole hash from the claim.
    Absent(u8),
}

impl Owner {
    /// The owner of a pool of the service `service` (a name hash) that no package provides.
    pub const fn absent(service: u32) -> Owner {
        Owner::Absent(service as u8)
    }
}

/// A pool: its owner and the hash of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolKey {
    pub(super) owner: Owner,
    pub(super) name: u32,
}

impl PoolKey {
    pub const fn new(owner: Owner, name: u32) -> PoolKey {
        PoolKey { owner, name }
    }

    pub const fn owner(&self) -> Owner {
        self.owner
    }

    pub const fn name(&self) -> u32 {
        self.name
    }
}

/// How the claims on a pool add up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aggregate {
    /// The sum of the claims.
    Sum,
    /// The largest claim of one consumer for each of `scale` units ([`VoiceTerms::load`]): every unit (a voice) may run any consumer's claim, so the largest counts for all units.
    Max { scale: u16, voice: VoiceTerms },
}

/// A resource a package declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceDecl {
    pub(super) name: u32,
    pub(super) limit: u32,
    pub(super) aggregate: Aggregate,
    /// The pool whose limit this pool's value also counts against (it must be declared already).
    pub(super) draws_from: Option<PoolKey>,
    /// Why the limit is what it is (`dkheader::limit_kind`): what CAPACITY reports and the menu shows as the reason for the limit.
    pub(super) limit_kind: u8,
    /// The 4 characters the menu shows for the pool (the `LABELS` item), or 4 zero bytes for none.
    pub(super) label: [u8; 4],
}

impl ResourceDecl {
    /// A pool that draws from no other.
    pub const fn new(name: u32, limit: u32, aggregate: Aggregate) -> ResourceDecl {
        ResourceDecl {
            name,
            limit,
            aggregate,
            draws_from: None,
            limit_kind: dkheader::limit_kind::BUDGET,
            label: [0; 4],
        }
    }

    /// Why the limit is what it is (`dkheader::limit_kind`).
    pub const fn with_limit_kind(mut self, limit_kind: u8) -> ResourceDecl {
        self.limit_kind = limit_kind;
        self
    }

    /// The 4 characters the menu shows for the pool.
    pub const fn with_label(mut self, label: [u8; 4]) -> ResourceDecl {
        self.label = label;
        self
    }

    pub const fn name(&self) -> u32 {
        self.name
    }

    pub const fn limit(&self) -> u32 {
        self.limit
    }

    /// This pool's value also counts against `parent`'s limit (the parent must be declared already).
    pub const fn drawing_from(mut self, parent: PoolKey) -> ResourceDecl {
        self.draws_from = Some(parent);
        self
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pool {
    pub(super) key: PoolKey,
    pub(super) limit: u32,
    pub(super) aggregate: Aggregate,
    pub(super) parent: Option<usize>,
    pub(super) limit_kind: u8,
    pub(super) label: [u8; 4],
}
