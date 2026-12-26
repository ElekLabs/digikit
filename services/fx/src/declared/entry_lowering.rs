//! [`Build::declare`]: declared effects ([`EffectEntry`], docs/design/parameter-table.md) as the collection the builder calls would have made: for each entry, the effect, its page
//! and its knobs. The order of the knobs is the order of the effect's words, and a saved project keeps a value by that place (`knobs/part_bytes`).
//!
//! A declaration has no page of its own for an effect: the page takes the effect's label, and its tab the short label. A decision over data: no core, no global, no `unsafe`.
use super::*;
use dkrt_abi::provider::Status;
use dkrt_sdk::*;

/// The MIX knob of an effect that does not set one.
const MIX_UNSET: u32 = 127;

/// `text` into the NUL-padded field `field`. A checked text is shorter than its field.
fn put<const N: usize>(field: &mut [u8; N], text: &[u8]) {
    for (to, &from) in field.iter_mut().zip(text.iter().take(N - 1)) {
        *to = from;
    }
}

impl Build {
    /// Fill this empty collection from `effects`, in the order of the header's keys table, which the collection has a place for each of. A module declares its effects one way:
    /// `E_DECL_TWICE` when builder calls made something already, `E_DECL_ID` for another number of effects than keys, `E_DECL_FULL` for more knobs than a page holds. A refusal
    /// of the first two changes nothing.
    pub fn declare(&mut self, effects: &[EffectEntry]) -> Result<(), Status> {
        if !self.is_empty() || self.err != 0 {
            return Err(E_DECL_TWICE);
        }
        if effects.len() != self.fxs.len() || effects.len() > self.pages.len() {
            return Err(E_DECL_ID);
        }
        if effects.iter().any(|e| e.knobs.len() > FX_KNOBS) {
            return Err(E_DECL_FULL);
        }
        for (index, effect) in effects.iter().enumerate() {
            let mut cfx = CFx {
                index: index as u32,
                page: index as i32,
                mix: effect.mix_def.unwrap_or(MIX_UNSET),
                ..F0
            };
            put(&mut cfx.name, effect.label);
            put(&mut cfx.short, effect.short_label);
            // no route declared: the effect runs on the master only, as one that never calls `dk_fx_set_routes`
            if effect.routes != 0 {
                cfx.routes_set = true;
                cfx.allowed = effect.routes;
                cfx.def = match effect.route_def {
                    0 => ROUTE_MASTER,
                    route => route,
                };
            }
            let mut page = CPage {
                owner: index as u8,
                ..G0
            };
            put(&mut page.name, effect.label);
            put(&mut page.short, effect.short_label);
            self.fxs[index] = cfx;
            self.pages[index] = page;
            self.nf += 1;
            self.np += 1;
            for entry in effect.knobs {
                let [fmin, fmax, fdef] = entry.dsp;
                let mut knob = CParam {
                    page: index as u8,
                    kind: entry.display,
                    fmin,
                    fmax,
                    fdef,
                    glyph: entry.glyph,
                    ..P0
                };
                put(&mut knob.name, entry.label);
                put(&mut knob.short, entry.short_label);
                *self.params.get_mut(self.nparam).ok_or(E_DECL_FULL)? = knob;
                self.nparam += 1;
            }
        }
        Ok(())
    }
}
