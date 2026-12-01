use crate::{Readers, TableError, COLUMNS_MAX, ROWS_MAX};

/// What the platform flashed for one table (`dk_table_desc`, sdk/include/dk/platform/table.h): the name hash, the rows, the first firmware number, the reader classes and
/// the bytes of a row in each column. The addresses of the columns and of the optional functions stay with the writer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableDesc {
    name: u32,
    capacity: u16,
    first: u16,
    readers: Readers,
    columns: u8,
    strides: [u16; COLUMNS_MAX],
    custom_fill: bool,
    custom_vacate: bool,
}

/// `DKPT`.
const MAGIC: u32 = 0x444b_5054;
const HEADER_BYTES: usize = 28;
const COLUMN_BYTES: usize = 12;

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn be16(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

impl TableDesc {
    /// A descriptor of `strides.len()` columns. Refused (`BadDesc`): no or too many rows, no or too many columns, a stride of 0, no reader class.
    pub fn new(
        name: u32,
        capacity: u16,
        first: u16,
        readers: u8,
        strides: &[u16],
    ) -> Result<TableDesc, TableError> {
        let readers = Readers::from_bits(readers).ok_or(TableError::BadDesc)?;
        if capacity == 0
            || capacity as usize > ROWS_MAX
            || strides.is_empty()
            || strides.len() > COLUMNS_MAX
            || strides.contains(&0)
        {
            return Err(TableError::BadDesc);
        }
        let mut s = [0; COLUMNS_MAX];
        s[..strides.len()].copy_from_slice(strides);
        Ok(TableDesc {
            name,
            capacity,
            first,
            readers,
            columns: strides.len() as u8,
            strides: s,
            custom_fill: false,
            custom_vacate: false,
        })
    }

    /// The descriptor from its flashed bytes (big-endian): the 28-byte header and the 12-byte entries of its columns.
    pub fn parse(header: &[u8], columns: &[u8]) -> Result<TableDesc, TableError> {
        if header.len() < HEADER_BYTES || be32(header, 0) != MAGIC {
            return Err(TableError::BadDesc);
        }
        let n = header[13] as usize;
        if n == 0 || n > COLUMNS_MAX || columns.len() < n * COLUMN_BYTES {
            return Err(TableError::BadDesc);
        }
        let mut strides = [0u16; COLUMNS_MAX];
        for (c, stride) in strides.iter_mut().enumerate().take(n) {
            *stride = be16(columns, c * COLUMN_BYTES + 4);
        }
        let mut d = TableDesc::new(
            be32(header, 4),
            be16(header, 8),
            be16(header, 10),
            header[12],
            &strides[..n],
        )?;
        d.custom_fill = be32(header, 16) != 0;
        d.custom_vacate = be32(header, 20) != 0;
        Ok(d)
    }

    pub fn name(&self) -> u32 {
        self.name
    }

    pub fn capacity(&self) -> u16 {
        self.capacity
    }

    /// The firmware number of row 0.
    pub fn first(&self) -> u16 {
        self.first
    }

    pub fn readers(&self) -> Readers {
        self.readers
    }

    pub fn columns(&self) -> u8 {
        self.columns
    }

    /// The bytes of one row in `column`; 0 for a column the table does not have.
    pub fn stride(&self, column: u8) -> u16 {
        if column < self.columns {
            self.strides[column as usize]
        } else {
            0
        }
    }

    /// The bytes of a whole row: the columns one after the other.
    pub fn row_bytes(&self) -> usize {
        self.strides[..self.columns as usize]
            .iter()
            .map(|&s| s as usize)
            .sum()
    }

    /// The platform fills a row with its own function instead of copying the columns.
    pub fn custom_fill(&self) -> bool {
        self.custom_fill
    }

    /// The platform vacates a row with its own function instead of copying the vacant values.
    pub fn custom_vacate(&self) -> bool {
        self.custom_vacate
    }
}

#[cfg(test)]
mod tests;
