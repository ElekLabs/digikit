//! `Waves`: the service's rows of the platform table `lfo_waves` (`core/lfo-table`), the waves the LFO tick reads (docs/plans/extensibility.md, section 4.3). A row is the 32 samples of a
//! wave, 64 bytes big-endian; its number is the firmware's wave number of the row, so `add_at` puts a wave back where a saved sound expects it. The table writes the cells under the
//! interrupt mask (its fill is the platform's `lfo_table_set`) and gives a vacated row the stock sine (`lfo_table_clear`): the service writes neither, and clears nothing when a module goes
//! (the lifecycle vacates the module's rows) or when the service stops (the table does). The handle is the service's, issued in `start_in`.
use crate::records::{MAX_SHAPES, SAMPLES};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_sdk::sticky::Range;
use dkrt_sdk::E_TABLE_FULL;

/// The name of the platform table (`[[table]]` of `core/lfo-table`).
pub const TABLE: &str = "lfo_waves";
/// Bytes of one row: the 32 samples.
pub const ROW_BYTES: usize = SAMPLES * 2;

/// The service's view of the table. All-zero bytes are the unbound state (`Provider::start_in` fills the owner with zero before `open`).
pub struct Waves {
    bound: bool,
    handle: u32,
}

impl Waves {
    /// Binds the table of the image (the first step of `start_in`). `E_MISSING` when the image has none: the service then does not start, so no shape is accepted that no LFO could play.
    pub fn open<C: CoreApi>(&mut self, core: &C) -> Result<(), Status> {
        let h = core.table(dkheader::name_hash(TABLE));
        if h < 0 {
            return Err(h);
        }
        *self = Waves {
            bound: true,
            handle: h as u32,
        };
        Ok(())
    }

    /// The wave numbers the table has: its `first` up, its capacity of them, at most `MAX_SHAPES`. The first is the wave range's (`RANGE.lo`) in every image. `None` when the table is not bound.
    pub fn range<C: CoreApi>(&self, core: &C) -> Option<Range> {
        let i = self
            .bound
            .then(|| core.table_info(self.handle).ok())
            .flatten()?;
        let n = u32::from(i.capacity).min(MAX_SHAPES as u32);
        (n > 0).then(|| Range {
            lo: u32::from(i.first),
            hi: u32::from(i.first) + n - 1,
        })
    }

    /// How many waves the table has (0 when it is not bound).
    pub fn capacity<C: CoreApi>(&self, core: &C) -> usize {
        self.range(core).map_or(0, |r| (r.hi - r.lo + 1) as usize)
    }

    /// Does the table have wave number `number`? (`first <= number < first + capacity`.)
    pub fn holds<C: CoreApi>(&self, core: &C, number: u32) -> bool {
        self.bound
            && core.table_info(self.handle).is_ok_and(|i| {
                number >= u32::from(i.first) && number - u32::from(i.first) < u32::from(i.capacity)
            })
    }

    /// The module with consumer id `consumer` (record index + 1) keeps wave `number`, which plays `samples` from now on. `key` names the row (the shape's key). The row is leased at
    /// `number`, which is free or held by this service. `E_TABLE_FULL` for a number the table does not have, `E_BUSY` for a leased row (the same consumer's too: `release` it first).
    /// Nothing changes on a refusal.
    pub fn put<C: CoreApi>(
        &self,
        core: &C,
        number: u32,
        consumer: u8,
        key: u32,
        samples: &[i16; SAMPLES],
    ) -> Result<(), Status> {
        if !self.holds(core, number) {
            return Err(E_TABLE_FULL);
        }
        let mut row = [0u8; ROW_BYTES];
        for (b, s) in row.chunks_exact_mut(2).zip(samples) {
            b.copy_from_slice(&s.to_be_bytes());
        }
        match core.table_add_at(self.handle, number, consumer, key, &row) {
            r if r < 0 => Err(r),
            _ => Ok(()),
        }
    }

    /// Gives wave `number` back to the sine (the row is vacated at once). For the row of a module that a replacing file takes over before the teardown.
    pub fn release<C: CoreApi>(&self, core: &C, number: u32) -> Result<(), Status> {
        match core.table_release(self.handle, number) {
            r if r < 0 => Err(r),
            _ => Ok(()),
        }
    }

    /// The consumer id of the module that keeps wave `number`; 0 when none does (or the table has no such wave).
    pub fn consumer<C: CoreApi>(&self, core: &C, number: u32) -> u8 {
        if self.bound {
            core.table_consumer(self.handle, number)
        } else {
            0
        }
    }
}
