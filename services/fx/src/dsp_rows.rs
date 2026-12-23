//! The effect rows of the DSP loader: what the DSP is told for each row (`DspRows`), the checks. Who holds a row is `Effects`.
//!
//! `DspRows`: the words published to the DSP for each effect row, and the claim, the clearing and the release of a module's rows. The owner of each row is `Effects`: the methods
//! here get the rows as arguments.
mod check;
mod publish;
use crate::image::{dyndsp, dynfx, fx_free_rows, fx_slot, fxiw};
pub(crate) use check::*;

use crate::effects::RowSet;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::*;
use dkrt_abi::link::{Owner, Sequence};
use dkrt_abi::mem::rd32;
use dkrt_abi::service::Claim;

/// Per effect row (the free rows of `core/dynfx`, in order): whether its pc word was written to the DSP (so it needs clearing), the pc, the byte addresses of the desc and the state,
/// the words p0 to p7 to publish, the MIX word (`MIX_ONE` unless the effect's page says otherwise), the route and the four amount words (published before the pc: a send effect never
/// runs on the master), and the flags word of its record (`FXF_*`: the routes the effect may run on and its default route; 0 = master only). All-zero bytes are the start: nothing
/// published, every word 0.
pub struct DspRows {
    published: [u8; MAX_FX],
    pc: [u32; MAX_FX],
    desc: [u32; MAX_FX],
    state: [u32; MAX_FX],
    par: [[u32; 8]; MAX_FX],
    mix: [u32; MAX_FX],
    route: [u32; MAX_FX],
    amt: [[u32; 4]; MAX_FX],
    flags: [u32; MAX_FX],
}

impl DspRows {
    /// A row's words went to the DSP and a failed sequence must clear them.
    pub fn published(&self, k: usize) -> bool {
        k < MAX_FX && self.published[k] != 0
    }

    /// The route word row `k` publishes (0 master, 1 send).
    pub fn route(&self, k: usize) -> u32 {
        if k < MAX_FX {
            self.route[k]
        } else {
            0
        }
    }

    /// The desc address, the state address and the MIX word row `k` publishes.
    pub fn desc_state_mix(&self, k: usize) -> [u32; 3] {
        if k < MAX_FX {
            [self.desc[k], self.state[k], self.mix[k]]
        } else {
            [0; 3]
        }
    }

    /// The pc word row `k` publishes.
    pub fn pc(&self, k: usize) -> u32 {
        if k < MAX_FX {
            self.pc[k]
        } else {
            0
        }
    }

    /// The four amount words row `k` publishes.
    pub fn amt(&self, k: usize) -> [u32; 4] {
        if k < MAX_FX {
            self.amt[k]
        } else {
            [0; 4]
        }
    }

    /// The flags word of the record row `k` was claimed for (`FXF_SEND`, `FXF_NOMASTER`, `FXF_DEFAULT_SEND`; 0 for a free row).
    pub fn flags(&self, k: usize) -> u32 {
        if k < MAX_FX {
            self.flags[k]
        } else {
            0
        }
    }

    /// The words p0 to p7 row `k` publishes.
    pub fn par(&self, k: usize) -> [u32; 8] {
        if k < MAX_FX {
            self.par[k]
        } else {
            [0; 8]
        }
    }

    /// What `init` declared for row `k`: its route flags (`Some`) and the defaults of the words p0 to p7 (`Some`).
    pub fn set_declared(&mut self, k: usize, flags: Option<u32>, par: Option<[u32; 8]>) {
        if k < MAX_FX {
            if let Some(f) = flags {
                self.flags[k] = f;
            }
            if let Some(p) = par {
                self.par[k] = p;
            }
        }
    }

    /// Set the MIX word an effect row publishes (before its rows go out).
    pub fn set_mix(&mut self, k: usize, bits: u32) {
        if k < MAX_FX {
            self.mix[k] = bits;
        }
    }

    /// Set the route and the four amount words an effect row publishes (before its rows go out).
    pub fn set_route(&mut self, k: usize, route: u32, amt: [u32; 4]) {
        if k < MAX_FX {
            self.route[k] = route;
            self.amt[k] = amt;
        }
    }

    /// An effect row whose words are in the DSP: published and no load in progress, so a live value can be set.
    ///
    /// # Safety
    /// The core's DSP state is the loader's, read on the UI task.
    pub unsafe fn live<C: CoreApi>(&self, core: &C, k: usize) -> bool {
        let d = core.dsp();
        k < MAX_FX && self.published[k] != 0 && d.phase == PH_IDLE && d.nwait == 0
    }

    /// The effect rows that are `live`: in the DSP, with no load going on.
    ///
    /// # Safety
    /// As `live`.
    pub unsafe fn live_rows<C: CoreApi>(&self, core: &C) -> RowSet {
        let mut rows = RowSet::default();
        let mut k = 0;
        while k < MAX_FX {
            if self.live(core, k) {
                rows.insert(k);
            }
            k += 1;
        }
        rows
    }

    /// The words of `rows`, one row for each effect record of the claim, in record order (`Effects::claim` took the rows); the claim's `state_at` moves past their states.
    ///
    /// # Safety
    /// `c` is the loader's claim of one module: its job entries lie in the section checked before.
    pub unsafe fn claim(&mut self, c: &mut Claim, rows: RowSet) {
        let (job, base) = (c.job, c.base);
        let mut state_at = c.state_at;
        let mut f = 0;
        for frow in 0..MAX_FX {
            if !rows.contains(frow) {
                continue;
            }
            let e = job.fxs.add(FX_REC as usize * f);
            f += 1;
            self.pc[frow] =
                L2_SW_BASE + (base + rd32(e.add(FX_PROCESS as usize)) - L2_BYTE_BASE) / 2;
            self.desc[frow] = base + rd32(e.add(FX_DESC as usize));
            self.state[frow] = base + state_at;
            state_at += (rd32(e.add(FX_STATE as usize)) + 7) & !7;
            for k in 0..8 {
                self.par[frow][k] = rd32(e.add(FX_PARAMS as usize + 4 * k));
            }
            self.mix[frow] = MIX_ONE;
            self.route[frow] = 0;
            self.amt[frow] = [0; 4];
            self.flags[frow] = rd32(e.add(FX_FLAGS as usize));
            self.published[frow] = 0;
        }
        c.state_at = state_at;
    }

    /// Give back the words of `rows` (their module's claim ends).
    pub fn release(&mut self, rows: RowSet) {
        for k in 0..MAX_FX {
            if rows.contains(k) {
                self.published[k] = 0;
                self.pc[k] = 0;
                self.desc[k] = 0;
                self.state[k] = 0;
                self.par[k] = [0; 8];
                self.mix[k] = MIX_ONE;
                self.route[k] = 0;
                self.amt[k] = [0; 4];
                self.flags[k] = 0;
            }
        }
    }

    /// Drop the live values of effect row `k` (its effect is gone): the link sends nothing more to the row. Safe to repeat.
    ///
    /// # Safety
    /// The link is the core's, used on the task that runs the loader or the UI.
    pub unsafe fn forget<C: CoreApi>(&self, core: &C, k: usize) {
        if let Some(s) = fx_slot(core, k, 0) {
            core.link_forget(WIN_FX, s.word, FX_ROW_WORDS);
        }
    }

    /// Free the rows of `rows` that were published: the pc first, so the chain skips the row at once; then the adapter's words (`was`, `dis`, the fault window and its count) back to 0,
    /// so the next effect on the row starts clean. False when a row could not be cleared (it stays published).
    ///
    /// # Safety
    /// The link and the image's table are the core's, used on the task that runs the loader.
    pub unsafe fn clear<C: CoreApi>(&mut self, core: &C, rows: RowSet) -> bool {
        if dynfx(core).is_null() {
            // Missing info is harmless only when no owned row was published.
            for k in 0..MAX_FX {
                if rows.contains(k) && self.published[k] != 0 {
                    return false;
                }
            }
            return true;
        }
        let first = fxiw(core, F_FIRST);
        for k in 0..MAX_FX {
            if rows.contains(k) && self.published[k] != 0 {
                let at = FX_ROW_WORDS * (first + k as u32);
                // one sequence per row: the pc first, so the chain skips the row at once, then the rest; the next effect on the row starts on the master route with
                // no amounts (finding 62)
                let mut seq = Sequence::new();
                seq.push(WIN_FX, at + FXW_PC, FX_FREE_PC);
                seq.push(WIN_FX, at + FXW_ROUTE, 0);
                let mut w = 0;
                while w < 4 {
                    seq.push(WIN_FX, at + FXW_AMT0 + w, 0);
                    w += 1;
                }
                seq.push(WIN_FX, at + FXW_WAS, 0);
                seq.push(WIN_FX, at + FXW_MIX, MIX_ONE);
                seq.push(WIN_FX, at + FXW_DIS, 0);
                seq.push(WIN_FX, at + FXW_WSTART, 0);
                seq.push(WIN_FX, at + FXW_WCOUNT, 0);
                self.forget(core, k); // no live value may reach the row after its clear
                if !core.link_run(Owner::Core, &seq) {
                    return false;
                }
                self.published[k] = 0;
            }
        }
        true
    }
}
