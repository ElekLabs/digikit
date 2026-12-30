//! The row pool (docs/plans/site-relay.md 3.12): the fixed block of row cells that the rows of every relay site are taken from.
//!
//! A cell is 16 bytes, 16-aligned (a flush of its line covers it exactly): `next` (the address of the next cell of the same site, 0 at the end), `row` (the callback), `arg` (the second
//! argument of the callback) and `owner` (the record plus one). The cells are `RELAY_ROWS` and follow the entries in the relay block `RuntimeMemory` claims at boot. `RowPool` owns which
//! cells are free and the callback-order key each taken cell was inserted with; it never writes a cell: [`SiteRows`](super::site_rows::SiteRows) writes the cells of its site and is the
//! only code that links them.
//!
//! The pool is a static of the loader and lives in `.bss`: every field is a plain integer or an array of them, and all zero is the empty pool.

use crate::package::provider_rows::SortKey;
use dkrt_sdk::E_PLAN_FIT;

/// Cells at most (`[limits.format] relay_rows`).
const ROWS_MAX: usize = dkheader::RELAY_ROWS as usize;
const _: () = assert!(ROWS_MAX <= 32, "the taken cells are one u32 mask");

/// A cell of the pool, by its place in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct CellId(u8);

/// The block of cells: where it is, which are taken (a bit each) and the key of each taken cell.
pub(crate) struct RowPool {
    base: u32,
    cells: u32,
    taken: u32,
    keys: [SortKey; ROWS_MAX],
}

impl RowPool {
    /// Bytes of a cell (`[limits.format] relay_row_bytes`).
    pub(super) const BYTES: u32 = dkheader::RELAY_ROW_BYTES;
    /// The words of a cell, as offsets from it (`CELL_NEXT`, `CELL_ROW` and `CELL_ARG` of `relay.s`).
    pub(super) const CELL_NEXT: u32 = 0;
    pub(super) const CELL_ROW: u32 = 4;
    pub(super) const CELL_ARG: u32 = 8;
    pub(super) const CELL_OWNER: u32 = 12;

    /// The pool that is not located: no cell, every `take` is refused.
    pub(super) const EMPTY: RowPool = RowPool {
        base: 0,
        cells: 0,
        taken: 0,
        keys: [(false, 0, 0); ROWS_MAX],
    };

    /// The pool of the cells in `bytes` bytes from `base` (16-aligned; as many cells as fit, at most `RELAY_ROWS`).
    pub(super) fn at(base: u32, bytes: u32) -> RowPool {
        debug_assert!(base & 15 == 0);
        RowPool {
            base,
            cells: (bytes / Self::BYTES).min(dkheader::RELAY_ROWS),
            taken: 0,
            keys: [(false, 0, 0); ROWS_MAX],
        }
    }

    /// How many cells are free.
    pub(super) fn free(&self) -> usize {
        self.cells as usize - self.taken.count_ones() as usize
    }

    /// Take the lowest free cell for a row that sorts at `key`. `E_PLAN_FIT` when none is free; nothing changes then.
    pub(super) fn take(&mut self, key: SortKey) -> Result<CellId, i32> {
        let i = (0..self.cells)
            .find(|i| self.taken & (1 << i) == 0)
            .ok_or(E_PLAN_FIT)?;
        self.taken |= 1 << i;
        self.keys[i as usize] = key;
        Ok(CellId(i as u8))
    }

    /// Give a cell back: it is free for the next `take`. A cell that is free stays free (idempotent).
    pub(super) fn give_back(&mut self, id: CellId) {
        self.taken &= !(1 << id.0);
    }

    /// The address of a cell.
    pub(super) fn addr(&self, id: CellId) -> u32 {
        self.base + id.0 as u32 * Self::BYTES
    }

    /// The cell at `addr`, if it is a taken cell of this pool.
    pub(super) fn taken_at(&self, addr: u32) -> Option<CellId> {
        let off = addr.checked_sub(self.base)?;
        let i = off / Self::BYTES;
        (off % Self::BYTES == 0 && i < self.cells && self.taken & (1 << i) != 0)
            .then_some(CellId(i as u8))
    }

    /// The key a taken cell was taken with.
    pub(super) fn key(&self, id: CellId) -> SortKey {
        self.keys[id.0 as usize]
    }
}

#[cfg(test)]
mod tests;
