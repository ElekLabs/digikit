//! Send effects: the route of a run-time effect and its send amounts, one for each track (docs/findings/64-fx-send-page.md; the DSP side is finding 62).
//!
//! A digikit effect runs on the master chain or on a send bus. The route is a setting (`route/<module id>` of the FX owner, one byte, 0 master, 1 send; the open project's, else the device's `fx/route/<module id>`)
//! and is read when the effect is registered. The effect's record says which routes are allowed and which is the default (`route`, `routes` of the DK_FX record; flags word of the
//! record): the default is used when the setting is not there or names a route the effect does not allow. DIGIKIT > FX ROUTING (the fx service) writes the setting through
//! `dkrt_settings_put`, and lists the effects with `dkrt_fx`; the device limits the send effects (`[limits] send_slots`, word 39 of the bound table: the cells of the send page); an effect whose saved route is the
//! send bus, with no cell left to give it, is refused at its load (`E_PLAN_FIT`, in the load's `MOD_LOAD` event, with a `MOD_LOG` entry "fx: no send slot"), so it never runs on another route than the one chosen. A send effect has a cell on the send page (the second page of the track FX key): one knob row (`params.fs<c>`) whose value is the halfword
//! `Sound[send_indices[c]]` of the current track's Sound object, so the firmware's own page code shows, edits and draws it (`FSH Send=40`). The row has the value class of the
//! kit's Delay rows (no p-lock) and no CC.
//!
//! The amount of the effect for track t of a kit is the byte `Sound_t[idx] >> 8` (0 .. 127) of the kit object: each kit has its own, and the words in RAM are the truth
//! (`KitAmounts` is the only code that reads and writes them). A turn changes the live kit only. The DSP row gets the live kit's amounts (words 19 to 22, finding 62). No Elektron
//! file holds an amount (finding 244): they are kept in fx's part of the project's `.dkp`, one entry for each send effect (`project_part`), and `fx/send/<module id>` (16 bytes,
//! device) is only read, as the amounts of a project that has none of its own. The design is in docs/design/digikit-project.md section 9, "Send amounts for each kit".
//!
//! Every UI-loop pass:
//!
//! - `project` (after the knobs'): an installed project image or a kit the stock loader ran on gets the saved amounts, and a kit that a kit from a file was written into gets the
//!   device's; a save that waits takes the amounts of all kits.
//! - `tick`: the live kit's words are read (a turn, a copy, a clear and an undo are all just the words). After the sound loader ran and stayed still for `SETTLE` passes, the live
//!   kit gets the amounts it had (a preset load keeps the track's amount).
//!
//! Everything runs in the UI task. `Sends` is a part of `Fx`: it imports no other part, only `effects`, `route`, `project_part` and `image`.
//!
//! `Sends`: the send cells, their amounts and the send page's row.
mod kit_amounts;
mod live;
mod project;
mod send_cell;
mod send_log;
#[cfg(test)]
mod tests;

use crate::image::send_layout::*;
use crate::project_part::{Kept, RowValues};
use dkrt_abi::dsp::MAX_FX;

/// The owner of the send cells. `bind` makes it, over all-zero bytes (no cell in use, the table of the send rows closed): `Fx` makes it in place. The verbs are `lease` (give an
/// effect row its cell), `arrive` (the effect's amounts into all kits), `tick` and `project` (the passes), `for_save` and `release`.
pub struct Sends {
    /// The sound loads last seen (the hook's count), passes left until they count as over, and the times the live kit's amounts were put back.
    nsound: u32,
    settle: u32,
    restores: u32,
    sent: u32,
    errors: u32,
    /// Per effect row: its cell + 1 (0: none, the effect runs on the master; `Effects` holds the route the effect runs on, the module id and the routes it allows).
    cell: [u8; MAX_FX],
    /// Per cell: its effect row + 1 (0: free). The one record of which cells are taken: `used` counts it.
    row: [u8; SEND_MAX],
    /// Per taken cell: the owner byte of the module whose effect has it, which holds the cell in the ledger.
    holder: [u8; SEND_MAX],
    /// The live kit object last seen, and for each cell the amounts it has (the 0 of a track is taken after `ZERO_PASSES` passes).
    kit: u32,
    live: [[u8; AMOUNTS]; SEND_MAX],
    zero_wait: [[u8; AMOUNTS]; SEND_MAX],
    /// For each cell the amounts of a kit that has none of its own: the device's, as read when the effect arrived.
    start: [[u8; AMOUNTS]; SEND_MAX],
    /// The amounts the project keeps, by the effect each cell holds (placed or parked).
    kept: Kept,
    /// The amount words the DSP row has taken, and the ones handed to the link as live values.
    dsp: [[u32; 4]; MAX_FX],
    want: [[u32; 4]; MAX_FX],
    name: [[u8; 16]; SEND_MAX],
    short: [[u8; 8]; SEND_MAX],
    /// The platform table of the send knobs' rows, opened in `start_in` (all-zero bytes: closed, every verb refuses). A row is leased to the module whose effect it is.
    rows: dkrt_svc_rows::RowTable,
}

impl Sends {
    /// Hand over the table of the send knobs' rows, as `image::open_rows` opened it.
    pub fn bind(&mut self, rows: dkrt_svc_rows::RowTable) {
        self.rows = rows;
        self.kept = Kept::new(RowValues::common());
    }

    /// Send cells in use: the cells that name an effect row.
    #[inline]
    pub fn used(&self) -> u32 {
        self.row.iter().filter(|&&r| r != 0).count() as u32
    }

    /// The effects whose amounts the part keeps free room for.
    pub(crate) fn placed(&self) -> usize {
        self.kept.placed()
    }

    /// The four amount words effect row `k` publishes with its route.
    pub fn amounts(&self, k: usize) -> [u32; 4] {
        self.dsp.get(k).copied().unwrap_or([0; 4])
    }
}
