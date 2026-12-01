use super::column_mem::{ColumnMem, COLUMN_BYTES};
use super::rt_tables::ImageTable;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::mem::{iw, FwMem};
use dkrt_tables::{Row, TableDesc, TableError, COLUMNS_MAX, TABLES_MAX};

/// The name of the info entry that lists the descriptors (`patchkit::platform_tables::TABLES_ENTRY`).
pub(crate) const ENTRY: &str = "tables";

/// Bytes of a flashed descriptor header (`dk_table_desc`, sdk/include/dk/platform/table.h).
const HEADER_BYTES: usize = 32;

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// `len` bytes of firmware memory at `at`, read as words (`len` is a multiple of 4, `at` is even: the descriptor is flashed 4-aligned).
unsafe fn bytes<M: FwMem, const N: usize>(mem: &M, at: u32, len: usize) -> [u8; N] {
    let mut out = [0u8; N];
    let mut i = 0;
    while i < len {
        out[i..i + 4].copy_from_slice(&mem.rd(at + i as u32).to_be_bytes());
        i += 4;
    }
    out
}

/// The tables of the image: the `tables` entry of the info table (`entry`, the words `count`, then the address of each descriptor), each descriptor read from firmware memory with its
/// columns, its platform functions and its row-state reserve. `BadDesc` for a descriptor the parser refuses, a column that is no whole entry, a missing reserve or a descriptor that is
/// not 4-aligned; `Full` for more than [`TABLES_MAX`].
///
/// `rows` gives the row-state reserve at an address of `count` rows ([`device_rows`] on the device; a host test of the image's bytes gives host memory).
///
/// # Safety
/// `entry` is the data of the info entry `tables`; every address in it is a descriptor of the image, whose row-state reserve is zeroed RAM that nothing else uses.
pub(crate) unsafe fn read<M: FwMem>(
    mem: &M,
    entry: *const u32,
    rows: impl Fn(u32, usize) -> &'static mut [Row],
) -> Result<[Option<ImageTable>; TABLES_MAX], TableError> {
    let count = iw(entry, 0) as usize;
    if count > TABLES_MAX {
        return Err(TableError::Full);
    }
    let mut out = [const { None }; TABLES_MAX];
    for (k, slot) in out.iter_mut().enumerate().take(count) {
        let at = iw(entry, 1 + k);
        if at % 4 != 0 {
            return Err(TableError::BadDesc);
        }
        let header: [u8; HEADER_BYTES] = bytes(mem, at, HEADER_BYTES);
        let n = header[13] as usize;
        if n == 0 || n > COLUMNS_MAX {
            return Err(TableError::BadDesc);
        }
        let columns_at = be32(&header, 24);
        let cols: [u8; COLUMNS_MAX * COLUMN_BYTES] = bytes(mem, columns_at, n * COLUMN_BYTES);
        let desc = TableDesc::parse(&header, &cols[..n * COLUMN_BYTES])?;
        let mut columns = [ColumnMem::NONE; COLUMNS_MAX];
        for (c, column) in columns.iter_mut().enumerate().take(n) {
            *column = ColumnMem::parse(&cols[c * COLUMN_BYTES..(c + 1) * COLUMN_BYTES]);
        }
        let state = be32(&header, 28);
        if state == 0 || state % 4 != 0 {
            return Err(TableError::BadDesc);
        }
        *slot = Some(ImageTable {
            rows: rows(state, desc.capacity() as usize),
            desc,
            columns,
            fill: be32(&header, 16),
            vacate: be32(&header, 20),
        });
    }
    Ok(out)
}

/// The row-state reserve of the image: its RAM at `state`, zeroed by the loader, a row of 12 bytes for each row of the table.
///
/// # Safety
/// `state` is the reserve of a descriptor of the image, which nothing else uses.
pub(crate) unsafe fn device_rows(state: u32, count: usize) -> &'static mut [Row] {
    core::slice::from_raw_parts_mut(DevAddr::new(state).ptr::<Row>(), count)
}

/// The boot step: reads the image's `tables` entry and starts the tables of this run. An image without the entry has no tables, so every table verb answers `E_MISSING`; a descriptor
/// the runtime refuses leaves them unstarted, the same way.
///
/// # Safety
/// The UI task, once per boot, before the first service starts.
pub(crate) unsafe fn boot() -> Result<usize, TableError> {
    use dkrt_abi::core_api::CoreApi;
    let entry = crate::package::core_api::REAL_CORE.info(dkheader::name_hash(ENTRY));
    if entry.is_null() {
        return Ok(0);
    }
    let tables = read(
        &crate::package::core_api::REAL_CORE,
        entry,
        |state, count| device_rows(state, count),
    )?;
    let n = tables.iter().flatten().count();
    super::start(tables.into_iter().flatten())?;
    Ok(n)
}

#[cfg(test)]
mod tests;
