//! `lfo` service, the WAVE maximum: the rows of the stock parameter table that hold the maximum of the LFO WAVE parameter, in the RAM copy the page and the encoder read.
//! [`WaveRange`] is the owner: it knows the stock addresses (a host build has none and writes no row), what the rows held before the first shape, and whether they hold the
//! shape maximum now. The UI task is its only user.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_NO_REGISTRY;
use dkrt_svc_rows::{rows_info, set_stock_range, stock_range};

/// The three WAVE rows of the parameter table (one for each LFO): the stock addresses of the table and of the rows, which the port file resolves (`cf.param.data.descriptor_table`,
/// `cf.lfo.data.wave_row.N`), and the pair (minimum, maximum) each row had before the first shape was loaded. Words 0: a host build with no firmware, which has no rows to write.
/// All-zero bytes are the unbound state.
pub struct WaveRange {
    table: u32,
    row: [u32; 3],
    /// the rows hold the shape maximum; `stock` has what to put back
    armed: bool,
    stock: [(u32, u32); 3],
}

impl WaveRange {
    /// The firmware addresses of the WAVE rows (`Lfo::bind_wave_rows`, from the words the file's `init` resolved): the stock table and the rows of the three LFOs. A host build
    /// does not call it; with `table` 0 the service writes no row and refuses nothing.
    pub(crate) fn bind(&mut self, table: u32, rows: [u32; 3]) {
        self.table = table;
        self.row = rows;
        self.armed = false;
    }

    /// The pairs (minimum, maximum) the three WAVE rows hold now, or `None` when the image cannot take the maximum: it has no registry table, or a row is not a stock row of its
    /// parameter table. Nothing is written.
    fn rows_now<C: CoreApi>(&self, core: &C) -> Option<[(u32, u32); 3]> {
        // SAFETY: the UI task; `core` is the bound core API
        let inf = unsafe { rows_info(core) };
        let mut now = [(0, 0); 3];
        let mut i = 0;
        while i < 3 {
            // SAFETY: the UI task; `core` is the bound core API
            now[i] = unsafe { stock_range(core, inf, self.table, self.row[i]) }?;
            i += 1;
        }
        Some(now)
    }

    /// Can the rows take a maximum? `E_NO_REGISTRY` when the image has no registry parameter table or a row is not a stock row; a host build (no firmware) always can. Changes nothing.
    pub(crate) fn check<C: CoreApi>(&self, core: &C) -> Result<(), Status> {
        if self.table == 0 || self.rows_now(core).is_some() {
            Ok(())
        } else {
            Err(E_NO_REGISTRY)
        }
    }

    /// Makes the maximum of the WAVE rows in the RAM copy of the parameter table the one that reaches `highest` (the highest loaded wave number, 0 when none is), and puts the
    /// stock pair back when the last shape is gone. The page and the encoder read the row through the firmware's range accessor, which reads the copy. Writes nothing when the
    /// image cannot take it (`check` says so first). Safe to repeat.
    pub(crate) fn follow<C: CoreApi>(&mut self, core: &C, highest: u32) {
        if self.table == 0 {
            return;
        }
        let Some(now) = self.rows_now(core) else {
            return;
        };
        // SAFETY: as in `rows_now`
        let inf = unsafe { rows_info(core) };
        let max = highest << 8;
        if !self.armed {
            if max == 0 {
                return;
            }
            self.stock = now;
            self.armed = true;
        }
        let mut i = 0;
        while i < 3 {
            let (min, top) = if max == 0 {
                self.stock[i]
            } else {
                (self.stock[i].0, max)
            };
            // SAFETY: the UI task; `core` is the bound core API
            unsafe { set_stock_range(core, inf, self.table, self.row[i], min, top) };
            i += 1;
        }
        self.armed = max != 0;
    }
}
