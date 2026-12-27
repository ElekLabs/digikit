//! The UI-loop pass over the live kit: what its words hold goes to the DSP, and after the sound loader ran the words are put back.
use super::kit_amounts::KitAmounts;
use super::Sends;
use crate::effects::{Effects, RowSet};
use crate::image::send_layout::*;
use crate::image::{counts, fx_slot, kit, send_info, DKRT_FXP_NFILE};
use core::sync::atomic::Ordering;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp;
use dkrt_abi::mem::iw;

pub(crate) fn words_of(amt: &[u8; AMOUNTS]) -> [u32; 4] {
    let mut out = [0u32; 4];
    let mut t = 0;
    while t < AMOUNTS {
        out[t / 4] |= (amt[t] as u32) << (8 * (t % 4));
        t += 1;
    }
    out
}

/// The assignments of a kit to the live kit that the hook counted.
pub(super) fn counts_of_assigns() -> u32 {
    DKRT_FXP_NFILE.load(Ordering::Relaxed)
}

impl Sends {
    /// Once per UI-loop pass (after the project's). `live` holds the effect rows the DSP is running and free to take a value. The amounts of every effect a cell holds, placed or
    /// parked, are read and put back alike: the kits are what a save takes.
    pub unsafe fn tick<C: CoreApi>(&mut self, core: &C, effects: &Effects, live: RowSet) {
        if !self.kept.holds_any() {
            return;
        }
        let inf = send_info(core);
        if inf.is_null() {
            return;
        }
        self.note_loads(core, inf);
        let kit = kit(core, inf);
        let amounts = KitAmounts::new(core, inf);
        if kit != 0 {
            self.follow(&amounts, kit);
        }
        let over = self.settle == 1;
        self.settle = self.settle.saturating_sub(1);
        if kit != 0 && !self.assigned_since(&amounts, kit) {
            if over {
                self.loads_over(&amounts, kit);
            } else if self.settle == 0 {
                self.turns(&amounts, kit);
            }
        }
        // the amounts go to the link as live values; the DSP's own copy follows the link's confirmation
        let mut k = 0;
        while k < dsp::MAX_FX {
            if effects.is_send(k) && live.contains(k) && self.cell[k] != 0 {
                let want = words_of(&self.live[usize::from(self.cell[k]) - 1]);
                let mut j = 0;
                while j < 4 {
                    if let Some(slot) = fx_slot(core, k, dsp::FXW_AMT0 + j as u32) {
                        if want[j] != self.want[k][j] {
                            core.link_set(slot, want[j]);
                            self.want[k][j] = want[j];
                        }
                        if self.dsp[k][j] != self.want[k][j]
                            && core.link_confirmed(slot) == Some(self.want[k][j])
                        {
                            self.dsp[k][j] = self.want[k][j];
                            self.sent += 1;
                        }
                    }
                    j += 1;
                }
            }
            k += 1;
        }
        self.errors = core.link_errors();
    }

    /// The sound loader zeroes the words of what it loads: when its count moved, wait until the loads are over before the live kit is read again.
    unsafe fn note_loads<C: CoreApi>(&mut self, core: &C, inf: *const u32) {
        let ns = core.rd(iw(inf, w::NSOUND));
        if ns != self.nsound {
            self.nsound = ns;
            self.settle = SETTLE;
        }
    }

    /// Cell `c` holds the amounts of an effect, placed or parked.
    fn holds(&self, c: usize) -> bool {
        self.kept.key(c).is_some()
    }

    /// Take the amounts of the kit object at `kit` as they are, zeros too (another kit, or words that fx wrote).
    pub(super) fn read<C: CoreApi>(&mut self, amounts: &KitAmounts<C>, kit: u32) {
        self.kit = kit;
        for c in 0..SEND_MAX {
            if self.holds(c) {
                self.live[c] = amounts.read(kit, c);
                self.zero_wait[c] = [0; AMOUNTS];
            }
        }
    }

    /// `kit` is the live kit now. What a load still owes belongs to the kit it was noted for (`self.kit`): that one gets it, then the new one is read.
    pub(super) fn follow<C: CoreApi>(&mut self, amounts: &KitAmounts<C>, kit: u32) {
        if kit == self.kit {
            return;
        }
        if self.settle > 0 && self.kit != 0 {
            self.loads_over(amounts, self.kit);
            self.settle = 0;
        }
        self.read(amounts, kit);
    }

    /// Bring the live kit to what it will hold when the loads are over, for a fold that comes before that. The wait goes on.
    pub(super) unsafe fn settle_now<C: CoreApi>(&mut self, core: &C, inf: *const u32) {
        if !self.kept.holds_any() {
            return;
        }
        self.note_loads(core, inf);
        let kit = kit(core, inf);
        if kit == 0 {
            return;
        }
        let amounts = KitAmounts::new(core, inf);
        self.follow(&amounts, kit);
        if !self.assigned_since(&amounts, kit) && self.settle > 0 {
            self.loads_over(&amounts, kit);
        }
    }

    /// A kit from the +Drive or SysEx became the live kit since the last look: it has no amounts of its own, so it gets the device's.
    fn assigned_since<C: CoreApi>(&mut self, amounts: &KitAmounts<C>, kit: u32) -> bool {
        let assigns = counts_of_assigns();
        if assigns == self.nassign {
            return false;
        }
        self.nassign = assigns;
        for c in 0..SEND_MAX {
            if self.holds(c) {
                self.live[c] = self.start[c];
            }
        }
        self.loads_over(amounts, kit);
        true
    }

    /// The sound loads are over: the kit gets back the amounts it had (a preset load, a track's sound reload).
    fn loads_over<C: CoreApi>(&mut self, amounts: &KitAmounts<C>, kit: u32) {
        for c in 0..SEND_MAX {
            if self.holds(c) {
                amounts.write(kit, c, &self.live[c]);
                self.zero_wait[c] = [0; AMOUNTS];
            }
        }
        self.restores += 1;
        counts().sends_restores = self.restores;
    }

    /// The live kit's words as they are now. A 0 is taken after `ZERO_PASSES` passes: the loader zeroes a word before its count moves.
    fn turns<C: CoreApi>(&mut self, amounts: &KitAmounts<C>, kit: u32) {
        for c in 0..SEND_MAX {
            if !self.holds(c) {
                continue;
            }
            for t in 0..AMOUNTS {
                let v = amounts.get(kit, c, t);
                if v == 0 && self.live[c][t] != 0 && self.zero_wait[c][t] < ZERO_PASSES {
                    self.zero_wait[c][t] += 1;
                } else {
                    self.live[c][t] = v;
                    self.zero_wait[c][t] = 0;
                }
            }
        }
    }
}
