//! [`Build::declare`]: the collection of a module that declares its effects in tables, filled from the entries the core gives (`CoreApi::declared_*`) as the builder calls
//! fill it: for each entry, the effect, its page and its knobs. The system package read and checked the tables: no module memory is read.
//!
//! The order of the parameter table is the order of the effect's words, and a saved project keeps a value by that place (`knobs/part_bytes`). A declaration has no page of
//! its own for an effect: the page takes the effect's label, and its tab the short label.
use super::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::{text, unit_kind, DeclaredCounts, DeclaredEffect, DeclaredParameter};
use dkrt_abi::provider::Status;
use dkrt_sdk::declaration as layout;
use dkrt_sdk::*;
use dkrt_svc_rows::builder::put_bytes;

/// The MIX knob of an effect that does not set one.
const MIX_UNSET: u32 = 127;

/// An entry the core could not give: the module damaged it since its load.
fn given(status: i32) -> Result<(), Status> {
    if status == OK {
        Ok(())
    } else {
        Err(E_FORMAT)
    }
}

impl Build {
    /// Fill the collection from the effects the module of `owner` (record index + 1) declares, `counts` entries of each table. A module with no table of effects keeps
    /// its collection; one that has the table and builder calls of the effects is `E_DECL_TWICE`, one whose table and keys table differ in length is `E_DECL_ID`, and more
    /// knobs than a page holds is `E_DECL_FULL`. Safe to repeat: the later passes of a commit find it filled.
    pub fn declare<C: CoreApi>(
        &mut self,
        core: &C,
        owner: u8,
        counts: DeclaredCounts,
    ) -> Result<(), Status> {
        if counts.effects == 0 || self.declared {
            return Ok(());
        }
        if !self.is_empty() {
            return Err(E_DECL_TWICE);
        }
        // the collection has a place for each effect of the header's keys table, in its order
        let n = usize::from(counts.effects);
        if n != self.fxs.len() || n > self.pages.len() {
            return Err(E_DECL_ID);
        }
        for i in 0..counts.effects {
            let mut effect = DeclaredEffect::EMPTY;
            given(core.declared_effect(owner, u32::from(i), &mut effect))?;
            self.declare_effect(usize::from(i), &effect)?;
            let mut knobs = 0;
            for p in 0..u32::from(counts.parameters) {
                let mut parameter = DeclaredParameter::EMPTY;
                given(core.declared_parameter(owner, p, &mut parameter))?;
                if parameter.unit_kind != unit_kind::EFFECT || parameter.unit != u32::from(i) {
                    continue;
                }
                knobs += 1;
                if knobs > FX_KNOBS {
                    return Err(E_DECL_FULL);
                }
                self.declare_knob(usize::from(i), &parameter)?;
            }
        }
        self.declared = true;
        match self.err {
            0 => Ok(()),
            e => Err(e),
        }
    }

    /// Effect `index` of the table and its page.
    fn declare_effect(&mut self, index: usize, effect: &DeclaredEffect) -> Result<(), Status> {
        let mut cfx = CFx {
            index: index as u32,
            page: index as i32,
            mix: if effect.flags & layout::EFFECT_FLAG_MIX_SET != 0 {
                effect.mix_def
            } else {
                MIX_UNSET
            },
            ..F0
        };
        let mut page = CPage {
            owner: index as u8,
            ..G0
        };
        let mut e = 0;
        put_bytes(&mut cfx.name, text(&effect.label), &mut e);
        put_bytes(&mut cfx.short, text(&effect.short_label), &mut e);
        put_bytes(&mut page.name, text(&effect.label), &mut e);
        put_bytes(&mut page.short, text(&effect.short_label), &mut e);
        self.fail(e);
        // no route declared: the effect runs on the master only, as one that never calls `dk_fx_set_routes`
        if effect.routes != 0 {
            cfx.routes_set = true;
            cfx.allowed = effect.routes;
            cfx.def = match effect.route_def {
                0 => ROUTE_MASTER,
                route => route,
            };
        }
        *self.fxs.get_mut(index).ok_or(E_DECL_ID)? = cfx;
        *self.pages.get_mut(index).ok_or(E_DECL_ID)? = page;
        self.nf += 1;
        self.np += 1;
        Ok(())
    }

    /// The next knob of the page of effect `index`.
    fn declare_knob(&mut self, index: usize, parameter: &DeclaredParameter) -> Result<(), Status> {
        let [fmin, fmax, fdef] = parameter.dsp;
        let mut knob = CParam {
            page: index as u8,
            kind: u32::from(parameter.display),
            fmin,
            fmax,
            fdef,
            glyph: parameter.glyph,
            ..P0
        };
        let mut e = 0;
        put_bytes(&mut knob.name, text(&parameter.label), &mut e);
        put_bytes(&mut knob.short, text(&parameter.short_label), &mut e);
        self.fail(e);
        *self.params.get_mut(self.nparam).ok_or(E_DECL_FULL)? = knob;
        self.nparam += 1;
        Ok(())
    }
}
