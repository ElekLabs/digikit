//! The `USES` entry: how many of a service's pools (or the core's) the module claims, and the typed readers of the generated pools.

use crate::{table::tag, PackageHeader};

/// Bytes of one `USES` item.
pub const USE_BYTES: usize = 12;

/// The owner of a `USES` item that claims rows of a platform table: `resource` is then the `name_hash` of the table, and `count` the rows the package takes of it
/// (a service's `[[service.uses]]`; a table the package holds whole is its `table:` limit instead). The ledger counts them against the pool `table.<name>`.
pub const TABLE_ROWS_OWNER: u32 = crate::name_hash("table");

/// One `USES` item: the module claims `count` of the pool `resource` (`name_hash`) of `owner` (a service, or `core`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Claim {
    pub owner: u32,
    pub resource: u32,
    pub count: u32,
}

impl<'a> PackageHeader<'a> {
    /// The claims of the module, one per `USES` item.
    pub fn claims(&self) -> impl Iterator<Item = Claim> + 'a {
        let me = *self;
        (0..self.count(tag::USES)).filter_map(move |i| {
            me.words(tag::USES, i).map(|w| Claim {
                owner: w.0,
                resource: w.1,
                count: w.2,
            })
        })
    }

    /// What the module claims of the pool `resource` of `owner` (0 when it lists none; a pool listed twice adds up).
    pub fn claim_of(&self, owner: u32, resource: u32) -> u32 {
        let mut sum = 0u32;
        let mut i = 0;
        while let Some(w) = self.words(tag::USES, i) {
            if w.0 == owner && w.1 == resource {
                sum = sum.saturating_add(w.2);
            }
            i += 1;
        }
        sum
    }

    /// What the module claims of `pool` (owner hash, name hash), as the generated `POOL_*` constants name it.
    pub fn claim_of_pool(&self, pool: (u32, u32)) -> u32 {
        self.claim_of(pool.0, pool.1)
    }

    pub fn machine_rows(&self) -> u32 {
        self.claim_of_pool(crate::POOL_MACHINE_ROWS)
    }

    pub fn param_rows(&self) -> u32 {
        self.claim_of_pool(crate::POOL_PARAM_ROWS)
    }

    pub fn page_rows(&self) -> u32 {
        self.claim_of_pool(crate::POOL_PAGE_ROWS)
    }

    /// The payload bytes of the record block the module keeps in the arena after `init` (0: it declares nothing).
    pub fn record_bytes(&self) -> u32 {
        self.claim_of_pool(crate::POOL_RECORD_BYTES)
    }

    /// The DSP instructions per block of one voice of the module's machines (0: not measured).
    pub fn dsp_cost_voice(&self) -> u32 {
        self.claim_of_pool(crate::POOL_DSP_COST_VOICE)
    }

    /// The DSP instructions per block of the module's effects, summed (0: not measured).
    pub fn dsp_cost_fx(&self) -> u32 {
        self.claim_of_pool(crate::POOL_DSP_COST_FX)
    }
}

#[cfg(test)]
mod tests;
