//! `BootRows`: the rows of the boot loop. Its modules have no records yet while it plans and loads them (PLANNED and INIT are steps of the loop, not states anything else reads), so
//! the loop keeps their rows here and hands each to its module's record at the end (`ModuleEntry::set_row`).
use super::BootRow;
use crate::plan::Verdict;
use dkrt_sdk::BOOT_ROWS;

/// One `BootRow` per selection index of the boot.
pub struct BootRows {
    rows: [BootRow; BOOT_ROWS],
}

impl BootRows {
    /// The start of a boot: every module SELECTED.
    pub const fn new() -> BootRows {
        BootRows {
            rows: [BootRow::SELECTED; BOOT_ROWS],
        }
    }

    /// Every module SELECTED again, row by row (no copy of the whole table on the stack: it is `60 * BOOT_ROWS` bytes, 3.8 KB at the ceiling).
    pub fn reset(&mut self) {
        for row in self.rows.iter_mut() {
            *row = BootRow::SELECTED;
        }
    }

    /// The row of selection index `k`; `None` past the table.
    pub fn row(&self, k: usize) -> Option<&BootRow> {
        self.rows.get(k)
    }

    pub fn row_mut(&mut self, k: usize) -> Option<&mut BootRow> {
        self.rows.get_mut(k)
    }

    /// The planner's verdict for module `k`.
    pub fn planned(&mut self, k: usize, verdict: Verdict) -> bool {
        self.row_mut(k).is_some_and(|r| r.planned(verdict))
    }

    /// The loader starts module `k`.
    pub fn init(&mut self, k: usize) -> bool {
        self.row_mut(k).is_some_and(|r| r.init())
    }

    /// The load of module `k` returned `code`.
    pub fn finished(&mut self, k: usize, code: i32) -> bool {
        self.row_mut(k).is_some_and(|r| r.finished(code))
    }
}

impl Default for BootRows {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
