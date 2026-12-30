//! The rows of the MEMORY page: one for every pool the runtime reports that has a menu label and a limit (a pool with no limit has no row). A share of a limit in bytes or DSP load reads as
//! percent, a count as used/limit, each with a bar. A pool whose limit is a table of the runtime itself (limit kind INTERNAL) is bounded by memory, not by the table: two rows without a bar,
//! the count and what is free of the arena.

use crate::row::{Picker, Row};
use dkrt_sdk::proto::{
    CORE_POOLS, CORE_POOL_ARENA, CORE_POOL_DSP_AREA, CORE_POOL_DSP_COST, CORE_POOL_HEAP,
};
use dkrt_sdk::DkrtPool;

#[cfg(test)]
mod tests;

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

/// Row `i` of the page of `pools` into `out`, `arena_free` the bytes left of the module arena; returns the rows the page has.
pub fn row(pools: &[DkrtPool], arena_free: u32, i: usize, out: &mut Row) -> usize {
    let mut g = Picker::new(i, out);
    for pool in pools.iter().filter(|p| p.label[0] != 0 && p.limit != 0) {
        if pool.limit_kind == LIMIT_INTERNAL {
            if let Some(row) = g.row(label(pool)) {
                row.value.out().number(pool.used);
            }
            if let Some(row) = g.row(b"FREE") {
                row.value.out().number(arena_free / 1024).put(" K");
            }
            continue;
        }
        let Some(row) = g.row(label(pool)) else {
            continue;
        };
        let used = pool.used.min(pool.limit);
        if percent(pool) {
            // `used * 100 / limit`, without leaving 32 bits for a large pool
            let share = used
                .checked_mul(100)
                .map_or_else(|| used / (pool.limit / 100), |u| u / pool.limit);
            row.value.out().number(share).put("%");
        } else {
            row.value
                .out()
                .number(pool.used)
                .put("/")
                .number(pool.limit);
        }
        (row.level, row.max) = (used, pool.limit);
    }
    g.count()
}
