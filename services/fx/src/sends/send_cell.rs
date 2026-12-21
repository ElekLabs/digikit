//! Register and remove the send cell of an effect row.
use super::amounts::words_of;
use super::Sends;
use crate::effects::Effect;
use crate::image::send_layout::*;
use crate::image::{page_cells, send_info};
use crate::placement;
use crate::route::Route;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp;
use dkrt_abi::mem::iw;
use dkrt_sdk::{logk, E_PLAN_FIT, OK};

/// The pool of the send cells in the ledger (`send_slots` of this service's manifest): a send effect takes one unit while it holds a cell.
const SEND_SLOTS: u32 = dkheader::name_hash("send_slots");

/// The text at `src` (up to `max` bytes, NUL terminated) into `dst`, the rest of `dst` zero.
unsafe fn copy(dst: &mut [u8], src: *const u8, max: usize) {
    let mut i = 0;
    while i < dst.len() {
        dst[i] = 0;
        i += 1;
    }
    i = 0;
    while i < max && i + 1 < dst.len() && *src.add(i) != 0 {
        dst[i] = *src.add(i);
        i += 1;
    }
}

impl Sends {
    /// Take the ledger unit of a send cell (the pool's limit is the device's send slots); false when the pool is spent.
    pub(crate) fn claim_cell<C: CoreApi>(&self, core: &C) -> bool {
        core.pool_claim(dkheader::SERVICE_EFFECT, SEND_SLOTS, 1) == dkrt_sdk::OK
    }

    /// Return the ledger unit of a send cell.
    pub(crate) fn release_cell<C: CoreApi>(&self, core: &C) {
        core.pool_release(dkheader::SERVICE_EFFECT, SEND_SLOTS, 1);
    }

    /// Effect row `k` (tab string `tab`) is about to be loaded as `effect`: read its route and amounts from the settings and, for an effect whose saved route is the send bus, give it a
    /// cell of the send page and mark `effect` as running on it. The caller sends the route and `amounts` to the DSP with the row. `OK`, or the refusal when the saved route is the send
    /// bus and no cell can be given: `E_PLAN_FIT` (the `send_slots` pool) when the image has no free cell or the ledger's pool is spent, else the table's own status for its refused row. A refusal leaves
    /// this service's state of row `k` as it was before. The caller places the effect (`Effects::place`) and publishes the route view once the page row has its owner.
    pub unsafe fn lease<C: CoreApi>(
        &mut self,
        core: &C,
        k: usize,
        effect: &mut Effect,
        tab: *const u8,
    ) -> i32 {
        if k >= dsp::MAX_FX {
            return OK;
        }
        let r = self.lease_row(core, k, effect, tab);
        if r != OK {
            self.clear_row(k);
        }
        r
    }

    unsafe fn lease_row<C: CoreApi>(
        &mut self,
        core: &C,
        k: usize,
        effect: &mut Effect,
        tab: *const u8,
    ) -> i32 {
        let owner = effect.module().byte();
        let inf = send_info(core);
        if !inf.is_null() {
            self.give_back_cell(core, inf, k);
        }
        // the planner decides the route; an effect whose route cannot be given does not load (an image with no send page serves the master only, one with a page and no cell is full)
        let cells = page_cells(core);
        let picked = placement::pick(
            effect.routes(),
            placement::setting(core, effect.id()),
            cells,
            self.used,
        );
        if inf.is_null() && picked.is_ok() {
            return OK;
        }
        let want = picked == Ok(Route::Send);
        let mut key = [0u8; KEY_MAX];
        let mut a = [0u8; AMOUNTS];
        let kn = effect.id().key(b"fx/send/", &mut key);
        if core.settings_get(&key[..kn], &mut a) != AMOUNTS as i32 {
            a = [0u8; AMOUNTS];
        }
        let mut t = 0;
        while t < AMOUNTS {
            if a[t] > 127 {
                a[t] = 127;
            }
            t += 1;
        }
        self.amt[k] = a;
        self.dsp[k] = words_of(&a);
        self.want[k] = self.dsp[k];
        let cells = cells.unwrap_or(0) as usize;
        let mut c = 0;
        while c < cells && self.row[c] != 0 {
            c += 1;
        }
        if picked.is_err() || want && !(c < cells && self.claim_cell(core)) {
            // a send effect that no cell can be given to does not load: it would run on another route than the one the user chose. The status is the ledger's own for a spent pool
            // (`E_PLAN_FIT`); the log entry (`MOD_LOG`, error level, source the module, value the effect row) names the pool, since the load's `MOD_LOAD` carries only the status.
            core.log(
                logk::MOD_LOG,
                logk::F_ERROR | (owner as u16) << logk::SOURCE_SHIFT,
                [
                    u32::from_be_bytes(*b"fx: "),
                    u32::from_be_bytes(*b"no s"),
                    u32::from_be_bytes(*b"end "),
                    u32::from_be_bytes(*b"slot"),
                    k as u32,
                ],
            );
            return E_PLAN_FIT;
        }
        if want {
            self.cell[k] = c as u8 + 1;
            self.row[c] = k as u8 + 1;
            self.used += 1;
            // the knob: label "<tab> Send", short name the tab; the value class of the Delay rows, the owner of the stock send row, the Sound index of the cell
            let mut i = 0;
            let mut name = [0u8; 16];
            while i < 3 && *tab.add(i) != 0 {
                name[i] = *tab.add(i);
                i += 1;
            }
            let tl = i;
            copy(&mut self.short[c], name.as_ptr(), tl);
            let suffix = b" Send";
            i = 0;
            while i < suffix.len() {
                name[tl + i] = suffix[i];
                i += 1;
            }
            copy(&mut self.name[c], name.as_ptr(), 16);
            let code = iw(inf, w::P_SEND) + c as u32;
            let rows = dkrt_svc_rows::rows_info(core);
            let (class, name, short) = (
                iw(inf, w::TPL_PERCENT),
                self.name[c].as_ptr() as u32,
                self.short[c].as_ptr() as u32,
            );
            // the table row (with the registry row of core/rows as its second column, published last), leased to the module whose effect it is
            let row = dkrt_svc_rows::lower_send_param_row(
                core,
                rows,
                class,
                iw(inf, w::TEMPLATE),
                iw(inf, w::IDX0 + c),
                name,
                short,
            );
            match self.rows.add_at(core, code, owner, code, &row) {
                Ok(()) => {
                    core.wr(iw(inf, w::ROW) + 8 + 4 * c as u32, code);
                    // every Sound array gets the stored amounts before it is read
                    self.restore = 0xffff;
                    self.kit = 0;
                    self.publish_count(core, inf);
                }
                Err(refused) => {
                    // the table refused the row: the cell is given back and the load is refused
                    self.row[c] = 0;
                    self.cell[k] = 0;
                    self.used -= 1;
                    self.release_cell(core);
                    return crate::row_refusal::of(core, &self.rows, refused);
                }
            }
            effect.on_send();
        }
        OK
    }

    /// Give back the cell of effect row `k` (if it has one).
    unsafe fn give_back_cell<C: CoreApi>(&mut self, core: &C, inf: *const u32, k: usize) {
        if self.cell[k] == 0 {
            return;
        }
        let c = self.cell[k] as usize - 1;
        core.wr(iw(inf, w::ROW) + 8 + 4 * c as u32, 0);
        let code = iw(inf, w::P_SEND) + c as u32;
        self.rows.release(core, code);
        self.row[c] = 0;
        self.cell[k] = 0;
        self.used -= 1;
        self.release_cell(core);
        let mut t = 0;
        while t < AMOUNTS {
            self.shown[c][t] = -1;
            t += 1;
        }
        self.publish_count(core, inf);
    }

    /// The effect row `k` is gone (its module was unloaded): its cell and its amounts. Safe to repeat.
    pub unsafe fn release<C: CoreApi>(&mut self, core: &C, k: usize) {
        if k >= dsp::MAX_FX {
            return;
        }
        let inf = send_info(core);
        if !inf.is_null() {
            self.give_back_cell(core, inf, k);
        }
        self.clear_row(k);
    }

    /// This service's own state of effect row `k` (amounts) back to nothing.
    fn clear_row(&mut self, k: usize) {
        self.amt[k] = [0; AMOUNTS];
        self.dsp[k] = [0; 4];
        self.want[k] = [0; 4];
    }
}
