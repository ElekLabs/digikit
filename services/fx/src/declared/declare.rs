//! [`Collection::declare`]: the collection of a module's effects, filled from the entries of its declaration tables that the core gives (`CoreApi::declared_*`): for each entry, the
//! effect and the knobs of its page. The system package read and checked the tables: no module memory is read.
//!
//! The order of the parameter table is the order of the effect's words, and a saved project keeps a value by that place (`knobs/part_bytes`). A declaration has no page of
//! its own for an effect: the page takes the effect's label, and its tab the short label.
use super::*;
use crate::click::Action;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::{
    unit_kind, DeclaredCounts, DeclaredEffect, DeclaredParameter, EFFECT_SHORT,
};
use dkrt_abi::provider::Status;
use dkrt_sdk::declaration as layout;
use dkrt_sdk::*;
use dkrt_svc_rows::declared_entry::given;

/// The MIX knob of an effect that does not set one.
const MIX_UNSET: u32 = 127;

impl Collection {
    /// Fill the collection from the effects the module of `owner` (record index + 1) declares, `counts` entries of each table. A module with no table of effects keeps
    /// an empty collection; one whose table and keys table differ in length is `E_DECL_ID`, and more knobs than a page holds is `E_DECL_FULL`. Safe to repeat: the later
    /// passes of a commit find it filled.
    pub fn declare<C: CoreApi>(
        &mut self,
        core: &C,
        owner: u8,
        counts: DeclaredCounts,
    ) -> Result<(), Status> {
        if counts.effects == 0 || self.declared {
            return Ok(());
        }
        // the collection has a place for each effect of the header's keys table, in its order
        let n = usize::from(counts.effects);
        if n != self.fxs.len() {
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
                if !parameter.is_of(unit_kind::EFFECT, u32::from(i)) {
                    continue;
                }
                knobs += 1;
                if knobs > FX_KNOBS {
                    return Err(E_DECL_FULL);
                }
                self.declare_param(usize::from(i), &parameter)?;
            }
        }
        self.declared = true;
        Ok(())
    }

    /// Effect `index` of the table.
    fn declare_effect(&mut self, index: usize, effect: &DeclaredEffect) -> Result<(), Status> {
        let mut cfx = CFx {
            index: index as u32,
            mix: if effect.flags & layout::EFFECT_FLAG_MIX_SET != 0 {
                effect.mix_def
            } else {
                MIX_UNSET
            },
            ..F0
        };
        // the texts of an entry are NUL padded; a field of the same size is taken whole
        cfx.name = effect.label;
        cfx.short[..EFFECT_SHORT].copy_from_slice(&effect.short_label);
        // no route declared: the effect runs on the master only
        if effect.routes != 0 {
            cfx.allowed = effect.routes;
            cfx.def = match effect.route_def {
                0 => ROUTE_MASTER,
                route => route,
            };
        }
        *self.fxs.get_mut(index).ok_or(E_DECL_ID)? = cfx;
        self.nf += 1;
        Ok(())
    }

    /// The next knob of the page of effect `index`.
    fn declare_param(&mut self, index: usize, parameter: &DeclaredParameter) -> Result<(), Status> {
        let [fmin, fmax, fdef] = parameter.dsp;
        let mut knob = CParam {
            fx: index as u8,
            kind: u32::from(parameter.display),
            fmin,
            fmax,
            fdef,
            glyph: parameter.glyph,
            // the callback of a click on the knob (`on_click` of the parameter entry) and the pointer handed back to it (`arg`)
            click: Action {
                callback: parameter.on_click,
                arg: parameter.arg,
            },
            ..P0
        };
        (knob.name, knob.short) = (parameter.label, parameter.short_label);
        *self.params.get_mut(self.nparam).ok_or(E_DECL_FULL)? = knob;
        self.nparam += 1;
        Ok(())
    }
}
