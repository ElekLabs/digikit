//! `Collection::declare`: the collection of a module's machines, filled from the entries of its declaration tables that the core gives (`CoreApi::declared_*`). The system package
//! read and checked the tables: no module memory is read and no device fact.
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
use dkrt_sdk::E_FORMAT;
use dkrt_svc_rows::declared_entry::given;

/// No place in the collection.
const NONE: u8 = u8::MAX;

impl Collection {
    /// Fill the collection from the machines the module of `owner` (record index + 1) declares, `counts` entries of each table. A module with no table of machines keeps
    /// an empty collection, and an entry the core cannot give (the module damaged it since its load) is `E_FORMAT`. The first refusal ends the fill and leaves the collection
    /// empty. Safe to repeat: the later passes of a commit find it filled.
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
        let filled = self.fill(core, owner, counts);
        match filled {
            Ok(()) => self.declared = true,
            Err(_) => self.clear(),
        }
        filled
    }

    fn fill<C: CoreApi>(&mut self, core: &C, owner: u8, counts: DeclaredCounts) -> Result<(), i32> {
        // SAFETY: the entries are integers and byte arrays, for which all zero bytes are a value; the core writes each whole before it is read. Zeroed on the stack, so that
        // the service file holds no empty entry.
        let (mut machine, mut parameter, mut def): (
            DeclaredMachine,
            DeclaredParameter,
            DeclaredPage,
        ) = unsafe { core::mem::zeroed() };
        // Machine `index` of the table: its row of the keys table is at the same place (`patchkit pack` holds the table to `[[machine]]` of module.toml).
        for index in 0..u32::from(counts.machines) {
            given(core.declared_machine(owner, index, &mut machine))?;
            let m = self.push_machine(index)?;
            (self.machines[m].name, self.machines[m].short) = (machine.label, machine.short_label);
            // the knob page is made with the first parameter: a machine without one has none
            let mut knobs = None;

            // where each entry of the parameter table went in the collection
            let mut at = [NONE; MAX_PA];
            for i in 0..u32::from(counts.parameters) {
                given(core.declared_parameter(owner, i, &mut parameter))?;
                if !parameter.is_of(unit_kind::MACHINE, index) {
                    continue;
                }
                let page = match knobs {
                    Some(page) => page,
                    None => {
                        let page = self.push_page(m)?;
                        (self.pages[page].name, self.pages[page].short) =
                            (machine.label, machine.short_label);
                        *knobs.insert(page)
                    }
                };
                let p = self.push_param(page)?;
                *at.get_mut(i as usize).ok_or(E_FORMAT)? = p as u8;
                self.declare_param(p, &parameter)?;
                // the lower one of a pair is earlier in the table, so it is in the collection
                if let Some(&lower) = at.get(parameter.above as usize) {
                    if lower != NONE {
                        self.bind_pair(usize::from(lower), p, parameter.min_gap)?;
                    }
                }
                // the list it depends on is earlier in the table too (a machine's `dsp` words: offered, retired, depends)
                if let Some(&list) = at.get(parameter.dsp[2] as usize) {
                    if list != NONE {
                        self.params[p].depends = list + 1;
                    }
                }
            }
            // the pages of this machine: the canvas pages, and the texts of the knob page (no `draw`). An encoder's parameter is found through `at`
            for i in 0..u32::from(counts.pages) {
                given(core.declared_page(owner, i, &mut def))?;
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
                let page = self.push_page(m)?;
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
                    self.bind_at(page, u32::from(bind.kind), value, encoder as u32)?;
                }
            }
        }
        Ok(())
    }

    fn declare_param(&mut self, p: usize, parameter: &DeclaredParameter) -> Result<(), i32> {
        let q = &mut self.params[p];
        (q.name, q.short) = (parameter.label, parameter.short_label);
        (q.min, q.max, q.def) = (parameter.min, parameter.max, parameter.def);
        q.row = u32::from(parameter.feel);
        q.role = u32::from(parameter.role);
        let flags = u32::from(parameter.flags);
        q.latched = flags & layout::PARAMETER_FLAG_LATCHED != 0;
        q.no_lfo = flags & layout::PARAMETER_FLAG_NO_LFO != 0;
        q.keeps_level = flags & layout::PARAMETER_FLAG_KEEPS_LEVEL != 0;
        q.glyph = parameter.glyph;
        q.click = parameter.on_click;
        q.click_arg = parameter.arg;
        [q.offered, q.retired] = [parameter.dsp[0], parameter.dsp[1]];
        // the range the load check keeps for every record: said here too, as a knob on the tune slot takes the stock row's range in place of its own
        if [q.min, q.max, q.def]
            .iter()
            .any(|&v| v as u32 > KNOB_WORD_MAX)
        {
            return Err(E_FORMAT);
        }
        Ok(())
    }
}
