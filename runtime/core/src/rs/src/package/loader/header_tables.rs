//! The header tables of the selection: the table of the module at each selection index, kept by the boot's planning (`capture`) and read by the plan, the keys and a live load's checks,
//! and whether the plan accepted that module. One owner for the three arrays that used to be the loader's; a reload check or a fit verdict overwrites a row while the old module's image
//! lives, so a row is never part of a module's record.

use super::TABLE_MAX;
use dkrt_abi::service::{SettleCtx, SettleList};
use dkrt_sdk::BOOT_ROWS;

/// What a row held, taken by `HeaderTables::snapshot` or `replace`: given back by `restore`.
pub(crate) struct Lent {
    bytes: [u8; TABLE_MAX],
    len: usize,
}

/// `BOOT_ROWS` rows of up to `TABLE_MAX` bytes (896 B in all for the row bytes of a module with a table), and the acceptance flag of each.
pub(crate) struct HeaderTables {
    bytes: [[u8; TABLE_MAX]; BOOT_ROWS],
    /// 0: the row has no table (the file is missing, torn, of the old format or has a larger table).
    len: [usize; BOOT_ROWS],
    /// Whether the module at each selection index stays (set by `number_boot_keys`, and by a live load): `keys_of` gives the keys of such a module only, so a module that was refused
    /// (a repeated key, no room, a missing need) takes no number from a service.
    accepted: [bool; BOOT_ROWS],
}

impl HeaderTables {
    pub(crate) const NEW: HeaderTables = HeaderTables {
        bytes: [[0; TABLE_MAX]; BOOT_ROWS],
        len: [0; BOOT_ROWS],
        accepted: [false; BOOT_ROWS],
    };

    /// The table kept at row `k` (empty when the row has none or `k` is out of range).
    pub(crate) fn table(&self, k: usize) -> &[u8] {
        match (self.bytes.get(k), self.len.get(k)) {
            (Some(bytes), Some(&len)) => &bytes[..len],
            _ => &[],
        }
    }

    /// Does row `k` hold a table?
    pub(crate) fn is_kept(&self, k: usize) -> bool {
        self.len.get(k).is_some_and(|&len| len != 0)
    }

    /// Keep `table` (at most `TABLE_MAX` bytes) at row `k`.
    pub(crate) fn keep(&mut self, k: usize, table: &[u8]) {
        self.bytes[k][..table.len()].copy_from_slice(table);
        self.len[k] = table.len();
    }

    /// Forget every table and acceptance (the start of a boot's planning).
    pub(crate) fn forget(&mut self) {
        self.len = [0; BOOT_ROWS];
        self.accepted = [false; BOOT_ROWS];
    }

    /// Did the plan accept the module at row `k`?
    pub(crate) fn is_accepted(&self, k: usize) -> bool {
        self.accepted.get(k).copied().unwrap_or(false)
    }

    pub(crate) fn set_accepted(&mut self, k: usize, accepted: bool) {
        self.accepted[k] = accepted;
    }

    /// The boot's numbering: the first `n` rows are accepted as `admitted` says, the rest not.
    pub(crate) fn accept_admitted(&mut self, admitted: &[bool; BOOT_ROWS], n: usize) {
        for (k, flag) in self.accepted.iter_mut().enumerate() {
            *flag = k < n && admitted[k];
        }
    }

    /// What row `k` holds now, for `restore` to put back after something else is kept there.
    pub(crate) fn snapshot(&self, k: usize) -> Lent {
        Lent {
            bytes: self.bytes[k],
            len: self.len[k],
        }
    }

    /// Put `table` at row `k` in place of what it held, for the length of one verdict; `restore` puts the old one back.
    pub(crate) fn replace(&mut self, k: usize, table: &[u8]) -> Lent {
        let lent = self.snapshot(k);
        self.keep(k, table);
        lent
    }

    /// Put back what `snapshot` took or `replace` displaced.
    pub(crate) fn restore(&mut self, k: usize, lent: Lent) {
        self.bytes[k] = lent.bytes;
        self.len[k] = lent.len;
    }

    /// What `number_keys` hands to the services: the tables of the accepted rows among the first `n`. A module that was refused gives none.
    #[inline(never)]
    ///
    /// # Safety
    /// `lists` holds `SettleCtx::backing_bytes(BOOT_ROWS)` bytes for as long as the context is used.
    pub(crate) unsafe fn settle_ctx(
        &self,
        n: usize,
        lists: *mut [SettleList; SettleCtx::LISTS_MAX],
    ) -> SettleCtx {
        let mut sel = SettleCtx::over(lists, BOOT_ROWS);
        sel.count = n;
        let mut i = 0;
        while i < n {
            if self.accepted[i] {
                sel.set_table(i, self.table(i));
            }
            i += 1;
        }
        sel
    }

    /// What a reload's `settle` hands to the services: the tables of the rows in `live`, in selection order. The count reaches the last live one.
    #[inline(never)]
    ///
    /// # Safety
    /// As for `settle_ctx`.
    pub(crate) unsafe fn live_settle_ctx(
        &self,
        live: &[bool; BOOT_ROWS],
        lists: *mut [SettleList; SettleCtx::LISTS_MAX],
    ) -> SettleCtx {
        let mut sel = SettleCtx::over(lists, BOOT_ROWS);
        let mut i = 0;
        while i < BOOT_ROWS {
            if live[i] {
                sel.count = i + 1;
                sel.set_table(i, self.table(i));
            }
            i += 1;
        }
        sel
    }
}

#[cfg(test)]
mod tests;
