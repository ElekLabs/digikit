//! `LoadsView`, `loads_v2` and `loads_v3`: the rows `LOADS` reports. A module with a record has its row in it; an index without one has the row the rules below give it, so every index of the
//! selection shows something.
use super::{BootRow, LOADS_ENTRY, LOADS_PAGED_HEAD, LOADS_PAGED_VERSION, LOADS_VERSION, NAME_LEN};
use dkrt_sdk::*;

/// What `loads_v2` reads: the boot's count, what kind of boot it was and the rows of the modules that have records.
pub struct LoadsView<'a> {
    /// The modules of the selection.
    pub count: usize,
    /// This boot loaded nothing because of safe mode.
    pub safe: bool,
    /// The boot loop is over: an index that has no record by now did not get one.
    pub settled: bool,
    /// The row of each index's record, `None` where it has none.
    pub rows: [Option<&'a BootRow>; BOOT_ROWS],
    /// The file name of each path of the selection's head record (the first `SEL_V1_PATHS`; the boot's longer list is gone after the boot): the name of a row without a record.
    /// A row past them has no name.
    pub heads: &'a [[u8; NAME_LEN]; SEL_V1_PATHS],
}

impl LoadsView<'_> {
    /// The row of index `k` (an index past the selection is SELECTED):
    /// - a record: its row;
    /// - no record in a safe boot: SKIPPED, `E_SAFE_MODE`, the name of the selection's path;
    /// - no record once the boot loop is over: FAILED, `E_NOMEM` (the small record that keeps a failed module's row could not be allocated), the name of the selection's path;
    /// - otherwise SELECTED.
    pub fn row(&self, k: usize) -> BootRow {
        if k >= self.count {
            return BootRow::SELECTED;
        }
        if let Some(row) = self.rows.get(k).copied().flatten() {
            return *row;
        }
        let mut row = BootRow::SELECTED;
        let head = self.heads.get(k).map_or(&[][..], trimmed);
        if self.safe {
            row.set_name(head);
            row.set_result(E_SAFE_MODE);
            row.skipped();
        } else if self.settled {
            row.set_name(head);
            row.set_result(E_NOMEM);
            row.planned(crate::plan::Verdict::Accepted);
            row.init();
            row.finished(E_NOMEM);
        }
        row
    }
}

/// The bytes of a NUL padded name.
fn trimmed(name: &[u8; NAME_LEN]) -> &[u8] {
    let n = name.iter().position(|&b| b == 0).unwrap_or(NAME_LEN);
    &name[..n]
}

/// Write the version 2 `LOADS` reply body into `out` (at least `loads_len(SEL_V1_PATHS)` bytes): `u8 version`, `u8 n`, then per module in selection order the
/// `LOADS_ENTRY` bytes, every number big endian. It holds the first `SEL_V1_PATHS` modules of the selection, what a v2 host was built for; `loads_v3` pages through the rest.
/// Returns the bytes written.
pub fn loads_v2(v: &LoadsView, out: &mut [u8]) -> usize {
    let n = v.count.min(SEL_V1_PATHS);
    out[0] = LOADS_VERSION;
    out[1] = n as u8;
    put_entries(v, 0, n, &mut out[2..]) + 2
}

/// Write the version 3 `LOADS` reply body into `out`, the page that starts at module `start`: `u8 version` (3), `u8 total` (the modules of the selection), `u8 start`, `u8 n`, then
/// `n` modules as in version 2. The page holds as many modules as `out` has room for, none when `start` is at or past `total`. A host asks again from `start + n` until it has `total`.
/// Returns the bytes written.
pub fn loads_v3(v: &LoadsView, start: usize, out: &mut [u8]) -> usize {
    let total = v.count.min(BOOT_ROWS);
    let first = start.min(total);
    let room = (out.len().saturating_sub(LOADS_PAGED_HEAD)) / LOADS_ENTRY;
    let n = (total - first).min(room);
    out[0] = LOADS_PAGED_VERSION;
    out[1] = total as u8;
    out[2] = first as u8;
    out[3] = n as u8;
    put_entries(v, first, n, &mut out[LOADS_PAGED_HEAD..]) + LOADS_PAGED_HEAD
}

/// The entries of modules `first` to `first + n` into `out`: the bytes written.
fn put_entries(v: &LoadsView, first: usize, n: usize, out: &mut [u8]) -> usize {
    let mut at = 0;
    let mut k = first;
    while k < first + n {
        let row = v.row(k);
        out[at..at + 4].copy_from_slice(&(row.result() as u32).to_be_bytes());
        out[at + 4] = row.state();
        out[at + 5..at + 8].copy_from_slice(&[0; 3]);
        out[at + 8..at + 12].copy_from_slice(&row.detail()[0].to_be_bytes());
        out[at + 12..at + 16].copy_from_slice(&row.detail()[1].to_be_bytes());
        out[at + 16..at + 16 + NEEDS_LEN].copy_from_slice(row.needs());
        out[at + 16 + NEEDS_LEN..at + LOADS_ENTRY].copy_from_slice(row.name());
        at += LOADS_ENTRY;
        k += 1;
    }
    at
}

#[cfg(test)]
mod tests;
