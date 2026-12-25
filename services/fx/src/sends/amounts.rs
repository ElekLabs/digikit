//! The UI-loop pass: stored amounts into the Sound arrays and turns back to the settings.
use super::Sends;
use crate::effects::{Effect, Effects, RowSet};
use crate::image::send_layout::*;
use crate::image::{counts, fx_slot, kit, send_info, tracks};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp;
use dkrt_abi::mem::iw;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::logk;

pub(crate) fn words_of(amt: &[u8; AMOUNTS]) -> [u32; 4] {
    let mut out = [0u32; 4];
    let mut t = 0;
    while t < AMOUNTS {
        out[t / 4] |= (amt[t] as u32) << (8 * (t % 4));
        t += 1;
    }
    out
}

impl Sends {
    /// The amounts of effect row `k` into the device's settings (`fx/send/<module id>`, one byte for each track). A refused write is logged: the amounts play on and the
    /// next turn writes them again.
    pub(crate) unsafe fn put_amounts<C: CoreApi>(&mut self, core: &C, effect: &Effect, k: usize) {
        let mut key = [0u8; KEY_MAX];
        let kn = effect.id().key(b"send/", &mut key);
        if let Err(refusal) =
            core.settings_put(Scope::Device, Owner::fx(), &key[..kn], &self.amt[k])
        {
            core.log(
                logk::MOD_LOG,
                logk::F_ERROR | (effect.module().byte() as u16) << logk::SOURCE_SHIFT,
                [
                    u32::from_be_bytes(*b"fx: "),
                    u32::from_be_bytes(*b"send"),
                    u32::from_be_bytes(*b" not"),
                    u32::from_be_bytes(*b" sav"),
                    refusal.status() as u32,
                ],
            );
        }
        self.puts += 1;
    }

    /// Once per UI-loop pass (after the knobs' own tick). `live` holds the effect rows the DSP is running and free to take a value.
    pub unsafe fn tick<C: CoreApi>(&mut self, core: &C, effects: &Effects, live: RowSet) {
        if self.used() == 0 {
            return;
        }
        let inf = send_info(core);
        if inf.is_null() {
            return;
        }
        // a kit, a pattern's kit or a project was loaded: wait until the loads are over, then write the amounts back
        let ns = core.rd(iw(inf, w::NSOUND));
        if ns != self.nsound {
            self.nsound = ns;
            self.settle = SETTLE;
        }
        let mut quiet = true;
        if self.settle != 0 {
            self.settle -= 1;
            if self.settle == 0 {
                self.restore = 0xffff;
            } else {
                quiet = false;
            }
        }
        if quiet {
            self.tracks(core, effects, inf);
        }
        // the amounts go to the link as live values; the DSP's own copy follows the link's confirmation
        let mut k = 0;
        while k < dsp::MAX_FX {
            if effects.is_send(k) && live.contains(k) {
                let want = words_of(&self.amt[k]);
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

    /// The 16 Sound arrays: the stored amounts back into those that need them, a turn of the knob in the others.
    pub(crate) unsafe fn tracks<C: CoreApi>(
        &mut self,
        core: &C,
        effects: &Effects,
        inf: *const u32,
    ) {
        let kit = kit(core, inf);
        if kit == 0 {
            return;
        }
        if kit != self.kit {
            self.kit = kit;
            self.restore = 0xffff;
        }
        let (off, stride) = (iw(inf, w::SOUND_OFF), iw(inf, w::SOUND_STRIDE));
        let mut changed = 0u32; // effect rows whose amounts changed
        let mut t = 0;
        let tracks = tracks(core);
        while t < tracks {
            let p = kit + off + stride * t as u32;
            let mut c = 0;
            while c < SEND_MAX {
                let k = self.row[c] as usize;
                if k != 0 {
                    let k = k - 1;
                    let at = p + SOUND_ARRAY + 2 * iw(inf, w::IDX0 + c);
                    if self.restore & (1 << t) != 0 {
                        let raw = (self.amt[k][t] as i32) << 8;
                        core.wr16(at, raw);
                        self.shown[c][t] = raw;
                        self.zero_wait[c][t] = 0;
                    } else {
                        let v = core.rd16(at);
                        if v == 0 && v != self.shown[c][t] && self.zero_wait[c][t] < ZERO_PASSES {
                            self.zero_wait[c][t] += 1;
                        } else if v != self.shown[c][t] {
                            self.zero_wait[c][t] = 0;
                            self.shown[c][t] = v;
                            let a = if v < 0 { 0 } else { (v >> 8).min(127) } as u8;
                            self.turns += 1;
                            if a != self.amt[k][t] {
                                self.amt[k][t] = a;
                                changed |= 1 << k;
                            }
                        } else {
                            self.zero_wait[c][t] = 0;
                        }
                    }
                }
                c += 1;
            }
            if self.restore & (1 << t) != 0 {
                self.restore &= !(1 << t);
                self.restores += 1;
            }
            t += 1;
        }
        let mut k = 0;
        while k < dsp::MAX_FX {
            if let Some(effect) = effects.effect(k) {
                if changed & (1 << k) != 0 {
                    self.put_amounts(core, effect, k);
                }
            }
            k += 1;
        }
        counts().sends_restores = self.restores;
    }
}
