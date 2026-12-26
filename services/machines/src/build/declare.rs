//! `Build::declare`: the collection of a module that declares its machines in tables, filled from the entries the core gives (`CoreApi::declared_*`) as the builder calls
//! fill it, so that both reach the rows by one lowering. The system package read and checked the tables: no module memory is read and no device fact.
//!
//! The order of the table is the order of the DSP words. Each machine with parameters gets its knob page, made from them: the page's name and tab are the machine's two labels, or the
//! texts of its entry in the page table with no `draw`. Its
//! canvas pages follow in table order, and each encoder of a page holds what the entry of that encoder says.
use super::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::{
    unit_kind, DeclaredCounts, DeclaredMachine, DeclaredPage, DeclaredParameter,
};
use dkrt_sdk::declaration as layout;
use dkrt_sdk::{E_DECL_TWICE, E_FORMAT, OK};

/// No place in the collection.
const NONE: u8 = u8::MAX;

impl Build {
    /// Fill the collection from the machines the module of `owner` (record index + 1) declares, `counts` entries of each table. A module with no table of machines keeps
    /// its collection; one that has the table and builder calls of the machines is `E_DECL_TWICE`, and an entry the core cannot give (the module damaged it since its load)
    /// is `E_FORMAT`. Safe to repeat: the later passes of a commit find it filled.
    ///
    /// The texts of an entry are NUL padded fields of the collection's sizes, so each is taken whole.
    pub fn declare<C: CoreApi>(
        &mut self,
        core: &C,
        owner: u8,
        counts: DeclaredCounts,
    ) -> Result<(), i32> {
        if counts.machines == 0 || self.declared {
            return Ok(());
        }
        if !self.is_empty() {
            return Err(E_DECL_TWICE);
        }
        // SAFETY: the entries are integers and byte arrays, for which all zero bytes are a value; the core writes each whole before it is read. Zeroed on the stack, so that
        // the service file holds no empty entry.
        let (mut machine, mut parameter, mut def): (
            DeclaredMachine,
            DeclaredParameter,
            DeclaredPage,
        ) = unsafe { core::mem::zeroed() };
        // Machine `index` of the table: its row of the keys table is at the same place (`patchkit pack` holds the table to `[[machine]]` of module.toml).
        for index in 0..u32::from(counts.machines) {
            if core.declared_machine(owner, index, &mut machine) != OK {
                return Err(E_FORMAT);
            }
            let Some(m) = self.push_machine(index) else {
                break;
            };
            (self.machines[m].name, self.machines[m].short) = (machine.label, machine.short_label);
            // the knob page is made with the first parameter: a machine without one has none, as with the builder calls
            let mut knobs = None;

            // where each entry of the parameter table went in the collection
            let mut at = [NONE; MAX_PA];
            for i in 0..u32::from(counts.parameters) {
                if core.declared_parameter(owner, i, &mut parameter) != OK {
                    return Err(E_FORMAT);
                }
                if parameter.unit_kind != unit_kind::MACHINE || parameter.unit != index {
                    continue;
                }
                if knobs.is_none() {
                    let Some(page) = self.push_page(m) else {
                        break;
                    };
                    (self.pages[page].name, self.pages[page].short) =
                        (machine.label, machine.short_label);
                    knobs = Some(page);
                }
                let Some(p) = knobs.and_then(|page| self.push_param(page)) else {
                    break;
                };
                *at.get_mut(i as usize).ok_or(E_FORMAT)? = p as u8;
                self.declare_param(p, &parameter);
                // the lower one of a pair is earlier in the table, so it is in the collection
                if let Some(&lower) = at.get(parameter.above as usize) {
                    if lower != NONE {
                        self.bind_pair(usize::from(lower), p, parameter.min_gap);
                    }
                }
            }
            // the pages of this machine: the canvas pages, and the texts of the knob page (no `draw`). An encoder's parameter is found through `at`
            for i in 0..u32::from(counts.pages) {
                if core.declared_page(owner, i, &mut def) != OK {
                    return Err(E_FORMAT);
                }
                if def.machine != index {
                    continue;
                }
                if def.draw == 0 {
                    if let Some(knobs) = knobs {
                        (self.pages[knobs].name, self.pages[knobs].short) =
                            (def.label, def.short_label);
                    }
                    continue;
                }
                let Some(page) = self.push_page(m) else {
                    break;
                };
                let g = &mut self.pages[page];
                (g.name, g.short) = (def.label, def.short_label);
                g.canvas = true;
                (g.flags, g.draw, g.input, g.arg) = (def.flags, def.draw, def.input, def.arg);
                for (encoder, bind) in def.binds.iter().enumerate() {
                    let value = match u32::from(bind.kind) {
                        layout::BIND_PARAM => match at.get(usize::from(bind.index)) {
                            Some(&p) if p != NONE => u32::from(p),
                            _ => return Err(E_FORMAT),
                        },
                        layout::BIND_LOCAL => u32::from(bind.index),
                        _ => continue,
                    };
                    self.bind_at(page, u32::from(bind.kind), value, encoder as u32);
                }
            }
        }
        self.declared = true;
        // a push past the room of the collection kept its refusal
        match self.err {
            0 => Ok(()),
            e => Err(e),
        }
    }

    fn declare_param(&mut self, p: usize, parameter: &DeclaredParameter) {
        let q = &mut self.params[p];
        (q.name, q.short) = (parameter.label, parameter.short_label);
        (q.min, q.max, q.def) = (parameter.min, parameter.max, parameter.def);
        q.row = u32::from(parameter.feel);
        q.role = u32::from(parameter.role);
        let flags = u32::from(parameter.flags);
        q.latched = flags & layout::PARAMETER_FLAG_LATCHED != 0;
        q.no_lfo = flags & layout::PARAMETER_FLAG_NO_LFO != 0;
        q.glyph = parameter.glyph;
        q.click = parameter.on_click;
        q.click_arg = parameter.arg;
        // the range the load check keeps for every record: said here too, as a knob on the tune slot takes the stock row's range in place of its own
        if [q.min, q.max, q.def]
            .iter()
            .any(|&v| v as u32 > KNOB_WORD_MAX)
        {
            self.fail(E_FORMAT);
        }
    }
}
