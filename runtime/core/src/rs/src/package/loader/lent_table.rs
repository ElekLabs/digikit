//! A module's header table put at its index for the length of one verdict of the ledger (`Rt::check_fit`), then put back: the manifest reads the tables the loader keeps, so the
//! pools and claims of a file that is not loaded yet are judged by keeping its table where the module will have it.
use super::*;

/// The table that an index held before `Loader::lend_table` replaced it.
pub(crate) struct Lent {
    bytes: [u8; TABLE_MAX],
    len: usize,
}

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// Keep the header table of the file at `path` at index `k`. `E_FORMAT` or `E_TOO_BIG` for a file that has no table the planner reads; the index is untouched then.
    pub(crate) unsafe fn lend_table(&mut self, k: usize, path: *const u8) -> Result<Lent, i32> {
        if k >= BOOT_ROWS {
            return Err(E_SEL_COUNT);
        }
        let staged = self.m.stage(path)?;
        let file = core::slice::from_raw_parts(staged.ptr, staged.size as usize);
        let (off, len) = table_span(file).ok_or(E_FORMAT)?;
        if len > TABLE_MAX {
            return Err(E_TOO_BIG);
        }
        if PackageHeader::parse(&file[off..off + len]).is_err() {
            return Err(E_FORMAT);
        }
        let lent = Lent {
            bytes: self.tables[k],
            len: self.table_len[k],
        };
        self.tables[k][..len].copy_from_slice(&file[off..off + len]);
        self.table_len[k] = len;
        Ok(lent)
    }

    /// Put back what `lend_table` replaced.
    pub(crate) fn return_table(&mut self, k: usize, lent: Lent) {
        self.tables[k] = lent.bytes;
        self.table_len[k] = lent.len;
    }
}
