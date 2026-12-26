//! [`Build::declare`]: a module's checked declaration (docs/design/parameter-table.md) as the collection its builder calls would have made: for each effect of the table, the effect, its
//! page and one knob for each of its parameters, in table order. The order of the knobs is the order of the effect's words, and a saved project keeps a value by that place
//! (`knobs/part_bytes`). Machines and settings in the same declaration are not the business of this service.
//!
//! A declaration has no page of its own for an effect: the page takes the effect's label, and its tab the short label. A decision over data: no core, no global, no `unsafe`.
use super::*;
use dkrt_abi::provider::Status;
use dkrt_sdk::declaration as layout;
use dkrt_sdk::*;
use module_tables::{Declaration, Memory, TableKind};

/// The MIX knob of an effect that does not set one.
const MIX_UNSET: u32 = 127;

/// `text` into the NUL-padded field `field`. A checked text is shorter than its field.
fn put<const N: usize>(field: &mut [u8; N], text: &[u8]) {
    for (to, &from) in field.iter_mut().zip(text.iter().take(N - 1)) {
        *to = from;
    }
}

impl Build {
    /// Fill this empty collection from the effects of `declaration`, which `module_tables::check` has accepted. The collection has a place for each effect of the header's keys
    /// table, in its order, so the table declares exactly those: `E_DECL_ID` for another number of effects.
    pub fn declare<M: Memory>(&mut self, declaration: &Declaration<'_, M>) -> Result<(), Status> {
        let effects = declaration.count(TableKind::Effects) as usize;
        if effects != self.fxs.len() || effects > self.pages.len() {
            return Err(E_DECL_ID);
        }
        for index in 0..effects {
            let effect = declaration.effect(index as u32).map_err(|_| E_FORMAT)?;
            let identity = effect.identity();
            let mut cfx = CFx {
                index: index as u32,
                page: index as i32,
                mix: if effect.flags() & layout::EFFECT_FLAG_MIX_SET != 0 {
                    effect.mix_def()
                } else {
                    MIX_UNSET
                },
                ..F0
            };
            put(&mut cfx.name, identity.label());
            put(&mut cfx.short, identity.short_label());
            // no route declared: the effect runs on the master only, as one that never calls `dk_fx_set_routes`
            if effect.routes() != 0 {
                cfx.routes_set = true;
                cfx.allowed = effect.routes();
                cfx.def = match effect.route_def() {
                    0 => ROUTE_MASTER,
                    route => route,
                };
            }
            let mut page = CPage {
                owner: index as u8,
                ..G0
            };
            put(&mut page.name, identity.label());
            put(&mut page.short, identity.short_label());
            self.fxs[index] = cfx;
            self.pages[index] = page;
            self.nf += 1;
            self.np += 1;
            self.declare_knobs(declaration, index, identity.id())?;
        }
        Ok(())
    }

    fn declare_knobs<M: Memory>(
        &mut self,
        declaration: &Declaration<'_, M>,
        page: usize,
        unit: &[u8],
    ) -> Result<(), Status> {
        for i in 0..declaration.count(TableKind::Parameters) {
            let parameter = declaration.parameter(i).map_err(|_| E_FORMAT)?;
            if parameter.unit() != Some(unit) {
                continue;
            }
            let [fmin, fmax, fdef] = parameter.dsp();
            let mut knob = CParam {
                page: page as u8,
                kind: u32::from(parameter.display()),
                fmin,
                fmax,
                fdef,
                glyph: parameter.glyph().unwrap_or(0),
                ..P0
            };
            put(&mut knob.name, parameter.label());
            put(&mut knob.short, parameter.short_label());
            *self.params.get_mut(self.nparam).ok_or(E_DECL_FULL)? = knob;
            self.nparam += 1;
        }
        Ok(())
    }
}
