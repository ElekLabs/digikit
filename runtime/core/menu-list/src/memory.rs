//! The rows of the MEMORY page: one for every pool the runtime reports that has a menu label and a limit (a pool with no limit has no row). A share of a limit in bytes or DSP load reads as
//! percent, a count as used/limit, each with a bar. A pool whose limit is a table of the runtime itself (limit kind INTERNAL) is bounded by memory, not by the table: two rows without a bar,
//! the count and what is free of the arena.

use crate::gauge::{GaugeRow, Gauges};
use dkrt_sdk::proto::{
    CORE_POOLS, CORE_POOL_ARENA, CORE_POOL_DSP_AREA, CORE_POOL_DSP_COST, CORE_POOL_HEAP,
};
use dkrt_sdk::DkrtPool;

#[cfg(test)]
mod tests;

/// The most rows the page has: every pool, and the second row of an internal one.
#[cfg(test)]
const ROWS: usize = dkrt_sdk::POOL_MAX + 4;

/// `DKRT_LIMIT_INTERNAL` of `dkrt.h` (a test compares them).
pub(crate) const LIMIT_INTERNAL: u32 = 4;

/// The core pools whose units are bytes or DSP load: their share reads as percent.
fn percent(pool: &DkrtPool) -> bool {
    pool.owner == dkheader::name_hash("core")
        && [
            CORE_POOL_ARENA,
            CORE_POOL_DSP_AREA,
            CORE_POOL_HEAP,
            CORE_POOL_DSP_COST,
        ]
        .iter()
        .any(|&i| CORE_POOLS[i].0 == pool.name)
}

/// The label without its padding.
fn label(pool: &DkrtPool) -> &[u8] {
    let end = pool
        .label
        .iter()
        .rposition(|&b| b != 0 && b != b' ')
        .map_or(0, |i| i + 1);
    &pool.label[..end]
}

/// The page of `pools` into `out`, `arena_free` the bytes left of the module arena; returns the rows written.
pub fn rows(pools: &[DkrtPool], arena_free: u32, out: &mut [GaugeRow]) -> usize {
    let mut g = Gauges::new(out);
    for pool in pools.iter().filter(|p| p.label[0] != 0 && p.limit != 0) {
        if pool.limit_kind == LIMIT_INTERNAL {
            g.row(label(pool), |t| {
                t.number(pool.used);
            });
            g.row(b"FREE", |t| {
                t.number(arena_free / 1024).put(" K");
            });
            continue;
        }
        let used = pool.used.min(pool.limit);
        let row = g.row(label(pool), |t| {
            if percent(pool) {
                // `used * 100 / limit`, without leaving 32 bits for a large pool
                let share = used
                    .checked_mul(100)
                    .map_or_else(|| used / (pool.limit / 100), |u| u / pool.limit);
                t.number(share).put("%");
            } else {
                t.number(pool.used).put("/").number(pool.limit);
            }
        });
        if let Some(row) = row {
            (row.level, row.max) = (used, pool.limit);
        }
    }
    g.count()
}
