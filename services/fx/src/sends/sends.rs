//! `Sends`: the send cells, the amount of each track and the send page's rows and count cell.
use crate::image::send_layout::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;

/// The owner of the send cells. All-zero bytes are its start state (no cell in use, the table of the send rows closed): `Fx` makes it in place. The verbs are `lease` (give an effect
/// row its cell), `tick` (the UI-loop pass over the Sound arrays) and `release`.
pub struct Sends {
    /// Loader count last seen, passes left until it counts as still, restores done, turns found, DSP words sent, failed, puts.
    pub(super) nsound: u32,
    pub(super) settle: u32,
    pub(super) restores: u32,
    pub(super) turns: u32,
    pub(super) sent: u32,
    pub(super) errors: u32,
    pub(super) puts: u32,
    /// The tracks (bit mask) whose Sound array gets the stored amounts before it is read.
    pub(super) restore: u32,
    /// Per effect row: its cell + 1 (0: none, the effect runs on the master; `Effects` holds the route the effect runs on, the module id and the routes it allows).
    pub(super) cell: [u8; MAX_FX],
    /// Per cell: its effect row + 1 (0: free). The one record of which cells are taken: `used` counts it.
    pub(super) row: [u8; SEND_MAX],
    /// The amounts, one byte for each track.
    pub(super) amt: [[u8; AMOUNTS]; MAX_FX],
    /// The amount words the DSP row has taken, and the ones handed to the link as live values.
    pub(super) dsp: [[u32; 4]; MAX_FX],
    pub(super) want: [[u32; 4]; MAX_FX],
    /// The live kit object last seen (the 16 Sound objects lie in it), and for each cell and track the raw value last written to or read from `Sound[idx]` (-1: none).
    pub(super) kit: u32,
    pub(super) shown: [[i32; AMOUNTS]; SEND_MAX],
    pub(super) zero_wait: [[u8; AMOUNTS]; SEND_MAX],
    pub(super) name: [[u8; 16]; SEND_MAX],
    pub(super) short: [[u8; 8]; SEND_MAX],
    /// The platform table of the send knobs' rows, opened in `start_in` (all-zero bytes: closed, every verb refuses). A row is leased to the module whose effect it is.
    pub(super) rows: dkrt_svc_rows::RowTable,
}

impl Sends {
    /// Hand over the table of the send knobs' rows, as `image::open_rows` opened it.
    pub fn bind(&mut self, rows: dkrt_svc_rows::RowTable) {
        self.rows = rows;
    }

    /// Send cells in use: the cells that name an effect row.
    #[inline]
    pub fn used(&self) -> u32 {
        self.row.iter().filter(|&&r| r != 0).count() as u32
    }

    /// The four amount words effect row `k` publishes with its route.
    pub fn amounts(&self, k: usize) -> [u32; 4] {
        self.dsp.get(k).copied().unwrap_or([0; 4])
    }

    /// The count cell of the track FX key's list: 2 (the send page follows the stock page) while a cell is in use, else 0 (the stock list).
    #[inline]
    pub(super) unsafe fn publish_count<C: CoreApi>(&self, core: &C, inf: *const u32) {
        core.wr(iw(inf, w::COUNT), if self.used() != 0 { 2 } else { 0 });
    }
}
