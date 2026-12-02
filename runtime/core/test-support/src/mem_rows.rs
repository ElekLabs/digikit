//! The table writer of `FakeCore`: [`FakeRows`] (the bytes of every column, the order of the writes) that also lands each write in the fake firmware memory, as `MaskedRows` does in the
//! image. A table placed with [`ColumnPlace`] therefore shows in `FakeCore::mem` the way a real row shows in firmware memory, so a service that reads a row back by address (a template, a
//! clone, the parameter row of a knob) sees what the table wrote. A table that is not placed is kept in `FakeRows` only.
use core::cell::RefCell;
use dkrt_abi::table_place::{ColumnPlace, Vacant};
use dkrt_table_fakes::FakeRows;
use dkrt_tables::{RowWriter, TableDesc, TableError};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::vec::Vec;

/// The words of the fake firmware memory by aligned address (big endian), shared by `FakeCore` and the writer.
pub(crate) type Memory = Rc<RefCell<BTreeMap<u32, u32>>>;

/// [`FakeRows`] with write-through to the fake memory for the tables placed with `place`.
pub struct MemRows {
    rows: FakeRows,
    mem: Memory,
    placed: Vec<(u32, Vec<ColumnPlace>)>,
}

impl MemRows {
    pub(crate) fn new(rows: FakeRows, mem: Memory) -> MemRows {
        MemRows {
            rows,
            mem,
            placed: Vec::new(),
        }
    }

    /// Table `d` lies in the fake memory at `columns` (one for each column of the descriptor).
    pub(crate) fn place(&mut self, d: &TableDesc, columns: &[ColumnPlace]) {
        assert_eq!(columns.len(), d.columns() as usize, "one place per column");
        for (i, c) in columns.iter().enumerate() {
            assert_eq!(
                c.stride,
                d.stride(i as u8),
                "column {i}: the stride of the descriptor"
            );
        }
        self.placed.retain(|(n, _)| *n != d.name());
        self.placed.push((d.name(), columns.to_vec()));
        // the image's free rows are built at boot: every row of the table starts as its vacant row
        for row in 0..d.capacity() {
            self.vacant_row(d, row);
        }
    }

    /// Every column of `row` holds its vacant value (a table that is not placed has no memory).
    fn vacant_row(&self, d: &TableDesc, row: u16) {
        let Some(cols) = self.columns(d) else { return };
        for (i, c) in cols.iter().enumerate() {
            let n = d.stride(i as u8) as usize;
            let at = c.base + row as u32 * n as u32;
            let bytes = match c.vacant {
                Vacant::Row(v) => self.get(
                    c.base
                        .wrapping_add((v as i32 as u32).wrapping_mul(n as u32)),
                    n,
                ),
                Vacant::Words(w, count) => {
                    let words = &w[..(count as usize).max(1)];
                    (0..n)
                        .map(|k| words[(k / 4) % words.len()].to_be_bytes()[k % 4])
                        .collect()
                }
            };
            self.put(at, &bytes);
        }
    }

    fn columns(&self, d: &TableDesc) -> Option<&[ColumnPlace]> {
        self.placed
            .iter()
            .find(|(n, _)| *n == d.name())
            .map(|(_, c)| c.as_slice())
    }

    fn put(&self, at: u32, bytes: &[u8]) {
        let mut m = self.mem.borrow_mut();
        for (i, b) in bytes.iter().enumerate() {
            let a = at + i as u32;
            let shift = 8 * (3 - (a & 3));
            let w = m.entry(a & !3).or_insert(0);
            *w = (*w & !(0xff << shift)) | ((*b as u32) << shift);
        }
    }

    fn get(&self, at: u32, n: usize) -> Vec<u8> {
        let m = self.mem.borrow();
        (0..n as u32)
            .map(|i| {
                let a = at + i;
                (m.get(&(a & !3)).copied().unwrap_or(0) >> (8 * (3 - (a & 3)))) as u8
            })
            .collect()
    }
}

impl core::ops::Deref for MemRows {
    type Target = FakeRows;
    fn deref(&self) -> &FakeRows {
        &self.rows
    }
}

impl core::ops::DerefMut for MemRows {
    fn deref_mut(&mut self) -> &mut FakeRows {
        &mut self.rows
    }
}

impl RowWriter for MemRows {
    fn fill(
        &mut self,
        d: &TableDesc,
        row: u16,
        column: u8,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        self.rows.fill(d, row, column, bytes)?;
        if let Some(c) = self.columns(d) {
            let at = c[column as usize].base + row as u32 * d.stride(column) as u32;
            self.put(at, bytes);
        }
        Ok(())
    }

    fn vacate(&mut self, d: &TableDesc, row: u16) {
        self.rows.vacate(d, row);
        self.vacant_row(d, row);
    }

    fn read(&self, d: &TableDesc, row: u16, column: u8, out: &mut [u8]) -> Result<(), TableError> {
        let Some(c) = self.columns(d) else {
            return self.rows.read(d, row, column, out);
        };
        if column >= d.columns() {
            return Err(TableError::Column);
        }
        if out.len() > d.stride(column) as usize {
            return Err(TableError::Size);
        }
        let at = c[column as usize].base + row as u32 * d.stride(column) as u32;
        out.copy_from_slice(&self.get(at, out.len()));
        Ok(())
    }

    fn settled(&mut self, d: &TableDesc, row: u16) -> bool {
        self.rows.settled(d, row)
    }
}

#[cfg(test)]
mod tests;
