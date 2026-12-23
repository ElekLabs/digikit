use super::column_mem::ColumnMem;
use super::{IrqMask, ModuleMemory};
use dkrt_abi::mem::FwMem;
use dkrt_tables::{fill_backwards, RowWriter, TableDesc, TableError, COLUMNS_MAX, TABLES_MAX};

/// Where one table lies in firmware memory, as the writer needs it.
struct TableMem {
    name: u32,
    columns: [ColumnMem; COLUMNS_MAX],
    /// Interrupt code or a task above the UI task reads the table: every write holds the interrupt mask.
    masked: bool,
    /// The platform's own fill and vacate functions (`dk_table_desc.fill`, `.vacate`); 0: copy the columns.
    fill: u32,
    vacate: u32,
}

/// The real [`RowWriter`] of the platform tables (docs/plans/extensibility.md, decision G and section 4.1). It writes the columns of a row into firmware memory:
///
/// - a **fill** writes the content and publishes last: the columns backwards, so the first column (the one the firmware reads to find the row) is written last;
/// - a **vacate** unpublishes first and then clears: the first column first, every column getting its vacant value (a row of the image, or a word repeated);
/// - a table that interrupt code or a task above the UI task reads is written with interrupts masked, a row at a time;
/// - a column whose bytes are whole aligned words is written as words, so a pointer is never seen half written;
/// - a table with fill and vacate functions of the platform (`custom_fill`, `custom_vacate`) is written by them, in one call;
/// - in a host or debug build a fill whose word points into a module refuses (`PtrRange`, case T5): a service copies what the firmware reads into its own or platform memory.
///
/// A write is done when it returns, so every vacate is settled.
pub(crate) struct MaskedRows<'m, M: FwMem, R: ModuleMemory, X: IrqMask> {
    mem: &'m M,
    modules: R,
    mask: X,
    tables: [Option<TableMem>; TABLES_MAX],
}

impl<'m, M: FwMem, R: ModuleMemory, X: IrqMask> MaskedRows<'m, M, R, X> {
    pub(crate) fn new(mem: &'m M, modules: R, mask: X) -> Self {
        MaskedRows {
            mem,
            modules,
            mask,
            tables: [const { None }; TABLES_MAX],
        }
    }

    /// Tells the writer where table `d` lies: one entry for each column, and the platform's fill and vacate functions (0: none). `Full` for more than [`TABLES_MAX`] tables,
    /// `BadDesc` when the columns are not the descriptor's.
    pub(crate) fn add_table(
        &mut self,
        d: &TableDesc,
        columns: &[ColumnMem],
        fill: u32,
        vacate: u32,
    ) -> Result<(), TableError> {
        if columns.len() != d.columns() as usize
            || columns
                .iter()
                .zip(0u8..)
                .any(|(c, i)| c.stride() != d.stride(i))
        {
            return Err(TableError::BadDesc);
        }
        let slot = self
            .tables
            .iter_mut()
            .find(|t| t.is_none())
            .ok_or(TableError::Full)?;
        let mut cols = [ColumnMem::NONE; COLUMNS_MAX];
        cols[..columns.len()].copy_from_slice(columns);
        *slot = Some(TableMem {
            name: d.name(),
            columns: cols,
            masked: d.readers().has_above_ui(),
            fill,
            vacate,
        });
        Ok(())
    }

    fn table(&self, d: &TableDesc) -> Result<&TableMem, TableError> {
        self.tables
            .iter()
            .flatten()
            .find(|t| t.name == d.name())
            .ok_or(TableError::Missing)
    }

    /// Runs `f` with the interrupt mask held when the table is read above the UI task.
    fn under<T>(&self, t: &TableMem, f: impl FnOnce() -> T) -> T {
        if !t.masked {
            return f();
        }
        let sr = self.mask.mask();
        let r = f();
        self.mask.restore(sr);
        r
    }

    /// T5: no aligned word of `bytes` (a column whose stride is whole words) points into a module. Host and debug builds only.
    fn check_pointers(&self, bytes: &[u8], stride: u16) -> Result<(), TableError> {
        if cfg!(debug_assertions) && stride % 4 == 0 {
            for w in bytes.chunks_exact(4) {
                if self
                    .modules
                    .holds(u32::from_be_bytes([w[0], w[1], w[2], w[3]]))
                {
                    return Err(TableError::PtrRange);
                }
            }
        }
        Ok(())
    }

    unsafe fn put(&self, at: u32, bytes: &[u8]) {
        if at % 4 == 0 && bytes.len() % 4 == 0 {
            for (i, w) in bytes.chunks_exact(4).enumerate() {
                self.mem.wr(
                    at + 4 * i as u32,
                    u32::from_be_bytes([w[0], w[1], w[2], w[3]]),
                );
            }
        } else {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.wr8(at + i as u32, *b as u32);
            }
        }
    }

    unsafe fn copy(&self, from: u32, to: u32, n: u16) {
        if from % 4 == 0 && to % 4 == 0 && n % 4 == 0 {
            for i in (0..n as u32).step_by(4) {
                self.mem.wr(to + i, self.mem.rd(from + i));
            }
        } else {
            for i in 0..n as u32 {
                self.mem.wr8(to + i, self.mem.rd8(from + i));
            }
        }
    }

    fn fill_column(
        &self,
        d: &TableDesc,
        t: &TableMem,
        row: u16,
        column: u8,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        if column >= d.columns() {
            return Err(TableError::Column);
        }
        let c = &t.columns[column as usize];
        if bytes.len() != c.stride() as usize {
            return Err(TableError::Size);
        }
        self.check_pointers(bytes, c.stride())?;
        unsafe { self.put(c.at(row), bytes) };
        Ok(())
    }

    fn vacate_column(&self, c: &ColumnMem, row: u16) {
        unsafe {
            match c.vacant_at() {
                Some(v) => self.copy(v, c.at(row), c.stride()),
                None => {
                    let at = c.at(row);
                    if at % 4 == 0 && c.stride() % 4 == 0 {
                        for i in (0..c.stride() as usize).step_by(4) {
                            let w = u32::from_be_bytes([
                                c.vacant_byte(i),
                                c.vacant_byte(i + 1),
                                c.vacant_byte(i + 2),
                                c.vacant_byte(i + 3),
                            ]);
                            self.mem.wr(at + i as u32, w);
                        }
                    } else {
                        for i in 0..c.stride() as usize {
                            self.mem.wr8(at + i as u32, c.vacant_byte(i) as u32);
                        }
                    }
                }
            }
        }
    }
}

impl<M: FwMem, R: ModuleMemory, X: IrqMask> RowWriter for MaskedRows<'_, M, R, X> {
    fn fill(
        &mut self,
        d: &TableDesc,
        row: u16,
        column: u8,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        let t = self.table(d)?;
        self.under(t, || self.fill_column(d, t, row, column, bytes))
    }

    fn fill_row(&mut self, d: &TableDesc, row: u16, bytes: &[u8]) -> Result<(), TableError> {
        if bytes.len() != d.row_bytes() {
            return Err(TableError::Size);
        }
        // T5 before the first write: a refused row leaves no half of it behind
        let mut at = 0;
        for c in 0..d.columns() {
            let n = d.stride(c) as usize;
            self.check_pointers(&bytes[at..at + n], d.stride(c))?;
            at += n;
        }
        if self.table(d)?.fill == 0 {
            // each column is its own masked write; the first column publishes the row
            return fill_backwards(self, d, row, bytes);
        }
        let t = self.table(d)?;
        let number = (d.first() + row) as usize;
        let r = self.under(t, || unsafe {
            // ast-grep-ignore: no-raw-device-address -- a buffer address handed to a firmware call: through DevAddr the package object moves by a few bytes
            self.mem.call(t.fill, &[number, bytes.as_ptr() as usize])
        });
        if (r as i32) < 0 {
            Err(TableError::Write)
        } else {
            Ok(())
        }
    }

    fn vacate(&mut self, d: &TableDesc, row: u16) {
        let Ok(t) = self.table(d) else { return };
        self.under(t, || {
            if t.vacate != 0 {
                unsafe { self.mem.call(t.vacate, &[(d.first() + row) as usize]) };
                return;
            }
            for c in t.columns[..d.columns() as usize].iter() {
                self.vacate_column(c, row);
            }
        });
    }

    fn read(&self, d: &TableDesc, row: u16, column: u8, out: &mut [u8]) -> Result<(), TableError> {
        if column >= d.columns() {
            return Err(TableError::Column);
        }
        let t = self.table(d)?;
        let c = &t.columns[column as usize];
        if out.len() > c.stride() as usize {
            return Err(TableError::Size);
        }
        // a column of the platform's own fill and vacate functions has no memory of its own (`base` 0)
        if t.fill != 0 && c.at(0) == 0 {
            return Err(TableError::Column);
        }
        let at = c.at(row);
        unsafe {
            if at.is_multiple_of(4) && out.len().is_multiple_of(4) {
                let (words, _) = out.as_chunks_mut::<4>();
                for (i, w) in words.iter_mut().enumerate() {
                    *w = self.mem.rd(at + 4 * i as u32).to_be_bytes();
                }
            } else {
                for (i, b) in out.iter_mut().enumerate() {
                    *b = self.mem.rd8(at + i as u32) as u8;
                }
            }
        }
        Ok(())
    }

    fn settled(&mut self, _: &TableDesc, _: u16) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
