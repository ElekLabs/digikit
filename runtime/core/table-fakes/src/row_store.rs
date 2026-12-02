use dkrt_tables::{RowWriter, TableDesc, TableError};
use std::collections::BTreeMap;
use std::ops::Range;
use std::vec;
use std::vec::Vec;

/// One write a table made, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Write {
    /// `RowWriter::fill` of one column of a row (the row's place in the table).
    Fill { row: u16, column: u8 },
    /// `RowWriter::vacate`: every column of the row got its vacant value.
    Vacate { row: u16 },
}

/// The row memory of the host tests: the bytes of every column of every row, the order of the writes, and a vacate that a test can leave unsettled. A cell never written holds the vacant byte.
pub struct FakeRows {
    vacant: u8,
    memory: BTreeMap<(u32, u16, u8), Vec<u8>>,
    log: Vec<Write>,
    unsettled: BTreeMap<(u32, u16), usize>,
    failing: usize,
}

impl FakeRows {
    /// Rows whose vacant value is `vacant` in every byte.
    pub fn new(vacant: u8) -> FakeRows {
        FakeRows {
            vacant,
            memory: BTreeMap::new(),
            log: Vec::new(),
            unsettled: BTreeMap::new(),
            failing: 0,
        }
    }

    /// The bytes of one column of a row.
    pub fn column(&self, d: &TableDesc, row: u16, column: u8) -> Vec<u8> {
        self.memory
            .get(&(d.name(), row, column))
            .cloned()
            .unwrap_or_else(|| vec![self.vacant; d.stride(column) as usize])
    }

    /// The bytes of a whole row, the columns one after the other.
    pub fn row(&self, d: &TableDesc, row: u16) -> Vec<u8> {
        (0..d.columns())
            .flat_map(|c| self.column(d, row, c))
            .collect()
    }

    /// Whether every column of the row holds the vacant value.
    pub fn is_vacant(&self, d: &TableDesc, row: u16) -> bool {
        self.row(d, row).iter().all(|&b| b == self.vacant)
    }

    /// The aligned big-endian words of the whole table that fall in `range`: the pointers into a package's memory.
    pub fn words_in(&self, d: &TableDesc, range: Range<u32>) -> usize {
        let mut n = 0;
        for r in 0..d.capacity() {
            let b = self.row(d, r);
            for at in (0..b.len() / 4 * 4).step_by(4) {
                n += range.contains(&word(&b[at..at + 4])) as usize;
            }
        }
        n
    }

    /// The writes so far, in order.
    pub fn log(&self) -> &[Write] {
        &self.log
    }

    pub fn clear_log(&mut self) {
        self.log.clear();
    }

    /// A vacate of `row` is settled only after `asks` calls of `settled` (a deferred write).
    pub fn settle_after(&mut self, d: &TableDesc, row: u16, asks: usize) {
        self.unsettled.insert((d.name(), row), asks);
    }

    /// The next `times` fills fail.
    pub fn fail_fills(&mut self, times: usize) {
        self.failing = times;
    }
}

fn word(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

impl RowWriter for FakeRows {
    fn fill(
        &mut self,
        d: &TableDesc,
        row: u16,
        column: u8,
        bytes: &[u8],
    ) -> Result<(), TableError> {
        if self.failing > 0 {
            self.failing -= 1;
            return Err(TableError::Write);
        }
        self.memory.insert((d.name(), row, column), bytes.to_vec());
        self.log.push(Write::Fill { row, column });
        Ok(())
    }

    fn vacate(&mut self, d: &TableDesc, row: u16) {
        for c in 0..d.columns() {
            self.memory.remove(&(d.name(), row, c));
        }
        self.log.push(Write::Vacate { row });
    }

    fn read(&self, d: &TableDesc, row: u16, column: u8, out: &mut [u8]) -> Result<(), TableError> {
        if column >= d.columns() {
            return Err(TableError::Column);
        }
        if out.len() > d.stride(column) as usize {
            return Err(TableError::Size);
        }
        out.copy_from_slice(&self.column(d, row, column)[..out.len()]);
        Ok(())
    }

    fn settled(&mut self, d: &TableDesc, row: u16) -> bool {
        match self.unsettled.get_mut(&(d.name(), row)) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        }
    }
}
