//! `Pages`: the page rows of the effect pages and the list of the FX view that the firmware reads. Both are statics (`DKRT_FXP_ROWS`, `DKRT_FXP_LIST_BUF`, in `image/`), because the
//! assembler of the hooks reads them by symbol; only `Pages` writes them. The strings the page rows point to are its own.
use crate::effects::Effects;
use crate::image::*;
use crate::text::copy_text;
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::mem::iw;
use dkrt_svc_rows::make_rep;

/// The owner of the page rows. All-zero bytes are its start state (no page): `Fx` makes it in place. The verbs are `publish` (an effect's page and the list with it), `unlist` (the
/// pages of effects that left, out of the list) and `retract` (one page row back to the reserved state).
pub struct Pages {
    /// The tab label and the title of each page, and the firmware strings (`make_rep`) that the page row's first two words point to.
    tab: [[u8; TEXT]; MAX_FX],
    title: [[u8; TEXT]; MAX_FX],
    rep_tab: [[u8; REP_SIZE]; MAX_FX],
    rep_title: [[u8; REP_SIZE]; MAX_FX],
}

impl Pages {
    /// The page of effect row `k` for the EFFECT record `b`: its tab and title, the nine `codes` of its knobs, and the list of the FX view with the page in it. `effects` already holds
    /// the effect (the list is built from the loaded rows).
    ///
    /// # Safety
    /// `b` is a validated EFFECT record; `k` is below the pages the image reserves.
    pub unsafe fn publish<C: CoreApi>(
        &mut self,
        core: &C,
        effects: &Effects,
        k: usize,
        b: *const u8,
        codes: [u32; 9],
    ) {
        let inf = info(core);
        let row = iw(inf, w::ROWS) + k as u32 * iw(inf, w::ROW_SIZE);
        copy_text(self.tab[k].as_mut_ptr(), b.add(16), 8);
        copy_text(self.title[k].as_mut_ptr(), b.add(24), TEXT);
        let tab = make_rep(self.rep_tab[k].as_mut_ptr(), self.tab[k].as_ptr(), false);
        let title = make_rep(
            self.rep_title[k].as_mut_ptr(),
            self.title[k].as_ptr(),
            false,
        );
        // the page row: codes, then the strings; the list publishes it
        let mut c = 0;
        while c < 9 {
            core.wr(row + 8 + 4 * c as u32, codes[c]);
            c += 1;
        }
        core.wr(row, tab);
        core.wr(row + 4, title);
        self.relist(core, inf, effects);
        self.publish_owners(effects);
    }

    /// The pages of effects that left: out of the list first (`effects` no longer holds them), so the firmware lists no page of them. `retract` then clears each page row.
    ///
    /// # Safety
    /// As `publish`.
    pub unsafe fn unlist<C: CoreApi>(&mut self, core: &C, effects: &Effects) {
        let inf = info(core);
        if inf.is_null() {
            return;
        }
        self.relist(core, inf, effects);
        self.publish_owners(effects);
    }

    /// The page row of effect row `k` back to the reserved state, with the empty string for its name and title so that no word of the row points into the state of the effect that left.
    /// Safe to repeat.
    ///
    /// # Safety
    /// As `publish`.
    pub unsafe fn retract<C: CoreApi>(&mut self, core: &C, k: usize) {
        let inf = info(core);
        if inf.is_null() {
            return;
        }
        let row = iw(inf, w::ROWS) + k as u32 * iw(inf, w::ROW_SIZE);
        let mut c = 0;
        while c < 9 {
            core.wr(row + 8 + 4 * c as u32, 0);
            c += 1;
        }
        let empty = make_rep(
            addr_of_mut!(DKRT_FXP_EMPTY) as *mut u8,
            b"\0".as_ptr(),
            false,
        );
        core.wr(row, empty);
        core.wr(row + 4, empty);
    }

    /// Who owns each page, into `DKRT_FX_COUNTS`.
    fn publish_owners(&self, effects: &Effects) {
        let c = counts();
        for k in 0..MAX_FX {
            c.page_owner[k] = effects.effect(k).map_or(0, |e| e.module().byte());
        }
    }

    /// Pages in use and the pages the image reserved (for CAPACITY-like reports and tests): (reserved, used).
    ///
    /// # Safety
    /// The core's table is read.
    pub unsafe fn counts<C: CoreApi>(core: &C, effects: &Effects) -> (u32, u32) {
        let inf = info(core);
        if inf.is_null() {
            return (0, 0);
        }
        let used = effects
            .iter()
            .filter(|(_, row)| row.effect().is_some())
            .count() as u32;
        (iw(inf, w::PAGES), used)
    }
}
