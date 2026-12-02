//! The platform table of one block of parameter rows (`param_rows.machine`, `param_rows.fx`, `param_rows.send`): the handle a service opens in `start_in` and the verbs by which it
//! fills and gives back a row. The table owns who wrote a row and who leases it; the service keeps no array of owners. A row is leased to the module that asked for it (`consumer`,
//! a module record + 1), so the module's stop vacates it (`vacate_consumer`) and the service's stop rewrites it (`remove_owner`) without a call of the service.
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::{E_MISSING, OK};

/// The words of a row that `RowTable::word` can reach (the first 20 of its first column: the longest prefix any lowering asks for).
pub(crate) const WORD_READ: usize = 20;

/// One opened table. `Copy`: a handle and two numbers.
#[derive(Clone, Copy)]
pub struct RowTable {
    /// The core's handle plus one: 0 is a table that is not open, so all-zero bytes are `CLOSED`.
    handle: u32,
    first: u32,
    capacity: u32,
}

impl RowTable {
    /// A table that is not open: every verb refuses (`E_MISSING`), no row is leased.
    pub const CLOSED: RowTable = RowTable {
        handle: 0,
        first: 0,
        capacity: 0,
    };

    /// Opens the table `name` for the service that is starting (`CoreApi::table`; only inside `start_in`, and only for a table the service holds). The negative status of the
    /// core when it refuses: `E_MISSING` when the image has no such table.
    pub fn open<C: CoreApi>(core: &C, name: &str) -> Result<RowTable, i32> {
        let h = core.table(dkheader::name_hash(name));
        if h < 0 {
            return Err(h);
        }
        let info = core.table_info(h as u32)?;
        Ok(RowTable {
            handle: h as u32 + 1,
            first: info.first as u32,
            capacity: info.capacity as u32,
        })
    }

    fn wire(&self) -> u32 {
        self.handle.wrapping_sub(1)
    }

    /// The firmware code of the table's first row.
    pub fn first(&self) -> u32 {
        self.first
    }

    /// The rows of the table.
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// Leases the first free row to `consumer` under `key`, filled from `row`. The row's code, or the core's refusal (`E_TABLE_FULL`, `E_EXISTS`).
    pub fn add<C: CoreApi>(
        &self,
        core: &C,
        consumer: u8,
        key: u32,
        row: &impl AsRef<[u8]>,
    ) -> Result<u32, i32> {
        let at = core.table_add(self.wire(), consumer, key, row.as_ref());
        if at < 0 {
            Err(at)
        } else {
            Ok(at as u32)
        }
    }

    /// Leases row `at` (a firmware code) to `consumer`: for a row whose place is the caller's (an effect knob's row is its effect's).
    pub fn add_at<C: CoreApi>(
        &self,
        core: &C,
        at: u32,
        consumer: u8,
        key: u32,
        row: &impl AsRef<[u8]>,
    ) -> Result<(), i32> {
        let r = core.table_add_at(self.wire(), at, consumer, key, row.as_ref());
        if r < 0 {
            Err(r)
        } else {
            Ok(())
        }
    }

    /// Makes the free row `at` the service's own under `key`, filled from `row` and with no consumer (a placeholder for a saved number): a stop of the module that had the number does
    /// not vacate it, the service's stop does. `E_BUSY` for a row that is not free.
    pub fn hold<C: CoreApi>(
        &self,
        core: &C,
        at: u32,
        key: u32,
        row: &impl AsRef<[u8]>,
    ) -> Result<(), i32> {
        let r = core.table_hold(self.wire(), at, key, row.as_ref());
        if r < 0 {
            Err(r)
        } else {
            Ok(())
        }
    }

    /// The leased row `at` becomes the service's own, filled from `row`, at once: the consumer leaves it and its stop no longer vacates it.
    pub fn park<C: CoreApi>(&self, core: &C, at: u32, row: &impl AsRef<[u8]>) -> Result<(), i32> {
        let r = core.table_park(self.wire(), at, row.as_ref());
        if r < 0 {
            Err(r)
        } else {
            Ok(())
        }
    }

    /// Reads the first `out.len()` bytes of column `column` of row `at` (at most the column's stride): the table is the one owner of the bytes. A negative status when it refuses.
    pub fn read<C: CoreApi>(&self, core: &C, at: u32, column: u8, out: &mut [u8]) -> i32 {
        if self.handle == 0 {
            return E_MISSING;
        }
        core.table_read(self.wire(), at, column, out)
    }

    /// Word `i` of the first column of row `at` (the table row, or the machine row: its first `4 i + 4` bytes are read); 0 when the table refuses.
    pub fn word<C: CoreApi>(&self, core: &C, at: u32, i: usize) -> u32 {
        let mut b = [0u8; 4 * crate::row_table::WORD_READ];
        if i >= crate::row_table::WORD_READ || self.read(core, at, 0, &mut b[..4 * i + 4]) < 0 {
            return 0;
        }
        u32::from_be_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
    }

    /// Gives row `at` back: it holds the table's vacant value and is free.
    pub fn release<C: CoreApi>(&self, core: &C, at: u32) -> i32 {
        if self.handle == 0 {
            return E_MISSING;
        }
        let r = core.table_release(self.wire(), at);
        if r < 0 {
            r
        } else {
            OK
        }
    }

    /// The module record + 1 that leases row `at` (0: free, or not in the table). One byte, so any task may ask.
    pub fn consumer<C: CoreApi>(&self, core: &C, at: u32) -> u8 {
        if self.handle == 0 {
            0
        } else {
            core.table_consumer(self.wire(), at)
        }
    }

    /// The consumers of the first `N` rows of the table, row `k` at index `k` (0: free; a row past the table has none, the core answers 0 for it).
    pub fn consumers<C: CoreApi, const N: usize>(&self, core: &C) -> [u8; N] {
        let mut out = [0u8; N];
        let mut k = 0;
        while k < N {
            out[k] = self.consumer(core, self.first + k as u32);
            k += 1;
        }
        out
    }

    /// Rows leased now.
    pub fn used<C: CoreApi>(&self, core: &C) -> u32 {
        if self.handle == 0 {
            return 0;
        }
        match core.table_info(self.wire()) {
            Ok(i) => i.leased as u32 + i.held as u32,
            Err(_) => 0,
        }
    }

    /// Rows free now.
    pub fn free<C: CoreApi>(&self, core: &C) -> u32 {
        self.capacity - self.used(core).min(self.capacity)
    }
}

#[cfg(test)]
mod tests;
