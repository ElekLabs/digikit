//! Send effects: the route of a run-time effect and its send amounts, one for each track (docs/findings/64-fx-send-page.md; the DSP side is finding 62).
//!
//! A digikit effect runs on the master chain or on a send bus. The route is a setting (`fx/route/<module id>`, one byte, 0 master, 1 send; step 2's store) and is read when the
//! effect is registered, at the boot. The effect's record says which routes are allowed and which is the default (`route`, `routes` of the DK_FX record; flags word of the
//! record): the default is used when the setting is not there or names a route the effect does not allow. SETTINGS > FX ROUTING (the fx service) writes the setting through
//! `dkrt_settings_put`, and lists the effects with `dkrt_fx`; the device limits the send effects (`[limits] send_slots`, word 39 of the bound table: the cells of the send page); an effect whose saved route is the
//! send bus, with no cell left to give it, is refused at its load (`E_PLAN_FIT`, in the load's `MOD_LOAD` event, with a `MOD_LOG` entry "fx: no send slot"), so it never runs on another route than the one chosen. A send effect has a cell on the send page (the second page of the track FX key): one knob row (`params.fs<c>`) whose value is the halfword
//! `Sound[send_indices[c]]` of the current track's Sound object, so the firmware's own page code shows, edits and draws it (`FSH Send=40`). The row has the value class of the
//! kit's Delay rows (no p-lock) and no CC.
//!
//! The amount of the effect for track t is the byte `Sound_t[idx] >> 8` (0 .. 127). It is kept in the settings (`fx/send/<module id>`, 16 bytes) and in the DSP row (words 19 to
//! 22, finding 62), never in an Elektron file: the sound loader zeroes the index (Load Kit, a pattern's kit, a project: the sound load hook counts the loads) and the
//! saver does not write it. `tick` (every UI-loop pass):
//!
//! - after the loader counter changed and stayed still for `SETTLE` passes, and when the live kit object changed (a pattern's kit), the stored amounts are written back
//!   into the Sound arrays of the 16 tracks first (so the zeroes of a load are never taken as a turn),
//! - then each Sound array is read: a value that is not the one last written or seen is a turn of the knob: the effect's amount for that track follows (a put into the
//!   settings, written to the card 2 s after the last change, and the DSP words, live values on the link through window 2 like the effect pages' values).
//!
//! Everything runs in the UI task (the settings store is not for other tasks). `Sends` is a part of `Fx`: it imports no other part, only `effects`, `route` and `image`.
//!
//! `Sends`: the send cells, the amount of each track and the send page's rows and count cell.
mod amounts;
mod send_cell;
mod send_log;
#[cfg(test)]
mod tests;

use crate::image::send_layout::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;

/// The owner of the send cells. All-zero bytes are its start state (no cell in use, the table of the send rows closed): `Fx` makes it in place. The verbs are `lease` (give an effect
/// row its cell), `tick` (the UI-loop pass over the Sound arrays) and `release`.
pub struct Sends {
    /// Loader count last seen, passes left until it counts as still, restores done, turns found, DSP words sent, failed, puts.
    nsound: u32,
    settle: u32,
    restores: u32,
    turns: u32,
    sent: u32,
    errors: u32,
    puts: u32,
    /// The tracks (bit mask) whose Sound array gets the stored amounts before it is read.
    restore: u32,
    /// Per effect row: its cell + 1 (0: none, the effect runs on the master; `Effects` holds the route the effect runs on, the module id and the routes it allows).
    cell: [u8; MAX_FX],
    /// Per cell: its effect row + 1 (0: free). The one record of which cells are taken: `used` counts it.
    row: [u8; SEND_MAX],
    /// The amounts, one byte for each track.
    amt: [[u8; AMOUNTS]; MAX_FX],
    /// The amount words the DSP row has taken, and the ones handed to the link as live values.
    dsp: [[u32; 4]; MAX_FX],
    want: [[u32; 4]; MAX_FX],
    /// The live kit object last seen (the 16 Sound objects lie in it), and for each cell and track the raw value last written to or read from `Sound[idx]` (-1: none).
    kit: u32,
    shown: [[i32; AMOUNTS]; SEND_MAX],
    zero_wait: [[u8; AMOUNTS]; SEND_MAX],
    name: [[u8; 16]; SEND_MAX],
    short: [[u8; 8]; SEND_MAX],
    /// The platform table of the send knobs' rows, opened in `start_in` (all-zero bytes: closed, every verb refuses). A row is leased to the module whose effect it is.
    rows: dkrt_svc_rows::RowTable,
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
    unsafe fn publish_count<C: CoreApi>(&self, core: &C, inf: *const u32) {
        core.wr(iw(inf, w::COUNT), if self.used() != 0 { 2 } else { 0 });
    }
}
