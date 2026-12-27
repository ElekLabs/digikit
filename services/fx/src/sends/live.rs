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
    /// Once per UI-loop pass (after the project's). `live` holds the effect rows the DSP is running and free to take a value.
    pub unsafe fn tick<C: CoreApi>(&mut self, core: &C, effects: &Effects, live: RowSet) {
        if self.used() == 0 {
            return;
        }
        let inf = send_info(core);
        if inf.is_null() {
            return;
        }
        // the sound loader zeroes the words of what it loads: wait until the loads are over before the live kit is read again
        let ns = core.rd(iw(inf, w::NSOUND));
        if ns != self.nsound {
            self.nsound = ns;
            self.settle = SETTLE;
        }
        let over = self.settle == 1;
        self.settle = self.settle.saturating_sub(1);
        let kit = kit(core, inf);
        if kit != 0 {
            let amounts = KitAmounts::new(core, inf);
            if kit != self.kit {
                self.read(&amounts, kit);
            }
            let assigns = counts_of_assigns();
            if assigns != self.nassign {
                self.nassign = assigns;
                self.assigned(&amounts, kit);
            } else if over {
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

    /// Cell `c` has an effect.
    fn held(&self, c: usize) -> bool {
        self.row[c] != 0
    }

    /// Take the amounts of the kit object at `kit` as they are, zeros too (another kit, or words that fx wrote).
    pub(super) fn read<C: CoreApi>(&mut self, amounts: &KitAmounts<C>, kit: u32) {
        self.kit = kit;
        for c in 0..SEND_MAX {
            if self.held(c) {
                self.live[c] = amounts.read(kit, c);
                self.zero_wait[c] = [0; AMOUNTS];
            }
        }
    }

    /// A kit from the +Drive or SysEx became the live kit: it has no amounts of its own, so it gets the device's.
    fn assigned<C: CoreApi>(&mut self, amounts: &KitAmounts<C>, kit: u32) {
        for c in 0..SEND_MAX {
            if self.held(c) {
                self.live[c] = self.start[c];
            }
        }
        self.loads_over(amounts, kit);
    }

    /// The sound loads are over: the live kit gets back the amounts it had (a preset load, a track's sound reload).
    fn loads_over<C: CoreApi>(&mut self, amounts: &KitAmounts<C>, kit: u32) {
        for c in 0..SEND_MAX {
            if self.held(c) {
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
            if !self.held(c) {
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
