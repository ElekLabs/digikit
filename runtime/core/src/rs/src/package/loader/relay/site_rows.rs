//! The rows of one relay site (docs/plans/site-relay.md 3.12): the ordered list of row cells that hangs off the `head` word of the site's entry.
//!
//! The list is in the callback order of the services (`provider_rows::SortKey`: ascending explicit order, ties by service name, services without an order after them); a new row goes in
//! before the first cell with a greater key, so a reload puts a service back where it was. One owner is a list of one cell, walked by the same loop as many. `SiteRows` is the only code that
//! writes `head` and a cell's `next`: a cell is written whole and flushed before it is linked, and it is linked or unlinked by one 32-bit write (of `head` or of its predecessor's `next`),
//! so a reader of the list sees it before or after, never between. The writers run under the rules of the site's context (the interrupt mask for interrupt and above-UI sites, the UI task for UI
//! sites, the park gate for task sites): no reader is inside a walk while the list changes, so a cell that is unlinked is given back to the [`RowPool`] at once.

use super::entry::RelayEntry;
use super::row_pool::RowPool;
use crate::package::loader::cf_code::word;
use crate::package::provider_rows::SortKey;
use dkrt_abi::package_platform::PackagePlatform;

/// The list of one site, by the address of its `head` word.
#[derive(Clone, Copy)]
pub(super) struct SiteRows {
    head: u32,
}

impl SiteRows {
    /// The rows of the site whose entry is `entry`.
    pub(super) fn of(entry: RelayEntry) -> SiteRows {
        SiteRows { head: entry.head() }
    }

    /// Write one word and flush its line (cells and the descriptor are 16-aligned).
    unsafe fn put<P: PackagePlatform>(p: &P, at: u32, value: u32) {
        p.write_word(at, value);
        p.flush(at & !15, 16);
    }

    /// The word that links the cell after `prev` (the cell address, 0 for the head): `head` or that cell's `next`.
    fn link_word(&self, prev: u32) -> u32 {
        if prev == 0 {
            self.head
        } else {
            prev + RowPool::CELL_NEXT
        }
    }

    /// Put a row of `owner` in the list at the place of `key`: the cell is taken from `rows`, written whole (next, row, arg, owner) and flushed, then linked by one write. The caller holds
    /// the rules of the site's context. `E_PLAN_FIT` when the pool has no free cell: nothing is written (the installer's plan has made sure of room before it writes).
    pub(super) unsafe fn insert<P: PackagePlatform>(
        &self,
        p: &P,
        rows: &mut RowPool,
        owner: u8,
        key: SortKey,
        row: u32,
        arg: u32,
    ) -> Result<(), i32> {
        let id = rows.take(key)?;
        let (mut prev, mut cur) = (0, word(p, self.head));
        while let Some(c) = rows.taken_at(cur) {
            if rows.key(c) > key {
                break;
            }
            prev = cur;
            cur = word(p, cur + RowPool::CELL_NEXT);
        }
        let cell = rows.addr(id);
        p.write_word(cell + RowPool::CELL_NEXT, cur);
        p.write_word(cell + RowPool::CELL_ROW, row);
        p.write_word(cell + RowPool::CELL_ARG, arg);
        p.write_word(cell + RowPool::CELL_OWNER, owner as u32 + 1);
        p.flush(cell, RowPool::BYTES);
        Self::put(p, self.link_word(prev), cell);
        Ok(())
    }

    /// Take every row of `owner` out of the list: each cell is unlinked by one write and given back to `rows`. Nothing when the owner has none (idempotent).
    pub(super) unsafe fn remove_owner<P: PackagePlatform>(
        &self,
        p: &P,
        rows: &mut RowPool,
        owner: u8,
    ) {
        let (mut prev, mut cur) = (0, word(p, self.head));
        while let Some(c) = rows.taken_at(cur) {
            let next = word(p, cur + RowPool::CELL_NEXT);
            if word(p, cur + RowPool::CELL_OWNER) == owner as u32 + 1 {
                Self::put(p, self.link_word(prev), next);
                rows.give_back(c);
            } else {
                prev = cur;
            }
            cur = next;
        }
    }

    /// How many rows `owner` has in the list.
    pub(super) unsafe fn count_of<P: PackagePlatform>(
        &self,
        p: &P,
        rows: &RowPool,
        owner: u8,
    ) -> usize {
        self.owners(p, rows).filter(|o| *o == owner).count()
    }

    /// How many rows the list has.
    pub(super) unsafe fn len<P: PackagePlatform>(&self, p: &P, rows: &RowPool) -> usize {
        self.owners(p, rows).count()
    }

    /// The owners of the rows, in list order.
    unsafe fn owners<'a, P: PackagePlatform>(
        &self,
        p: &'a P,
        rows: &'a RowPool,
    ) -> impl Iterator<Item = u8> + 'a {
        let mut cur = word(p, self.head);
        core::iter::from_fn(move || {
            rows.taken_at(cur)?;
            let owner = word(p, cur + RowPool::CELL_OWNER) as u8 - 1;
            cur = word(p, cur + RowPool::CELL_NEXT);
            Some(owner)
        })
    }

    /// The owners of the rows in list order, for a test.
    #[cfg(test)]
    pub(super) unsafe fn walk<P: PackagePlatform>(
        &self,
        p: &P,
        rows: &RowPool,
    ) -> std::vec::Vec<u8> {
        self.owners(p, rows).collect()
    }
}

#[cfg(test)]
mod tests;
