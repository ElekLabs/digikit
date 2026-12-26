//! `Build::declare`: the collection of a module that declares its machines in tables, filled from the entries the core gives (`CoreApi::declared_*`) as the builder calls
//! fill it, so that both reach the rows by one lowering. The system package read and checked the tables: no module memory is read and no device fact.
//!
//! The order of the table is the order of the DSP words. Each machine gets its knob page, made from its parameters: the page's name and tab are the machine's two labels. Its
//! canvas pages follow in table order, and each encoder of a page holds what the entry of that encoder says.
use super::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::{
    text, unit_kind, DeclaredCounts, DeclaredMachine, DeclaredPage, DeclaredParameter,
};
use dkrt_sdk::declaration as layout;
use dkrt_sdk::{E_DECL_TWICE, E_FORMAT, OK};
use dkrt_svc_rows::builder::put_bytes;

/// No place in the collection.
const NONE: u8 = u8::MAX;

/// An entry the core could not give: the module damaged it since its load.
fn given(status: i32) -> Result<(), i32> {
    if status == OK {
        Ok(())
    } else {
        Err(E_FORMAT)
    }
}

impl Build {
    /// Fill the collection from the machines the module of `owner` (record index + 1) declares, `counts` entries of each table. A module with no table of machines keeps
    /// its collection; one that has the table and builder calls of the machines is `E_DECL_TWICE`. Safe to repeat: the later passes of a commit find it filled.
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
        for i in 0..u32::from(counts.machines) {
            let mut machine = DeclaredMachine::EMPTY;
            given(core.declared_machine(owner, i, &mut machine))?;
            self.declare_machine(core, owner, counts, i, &machine)?;
        }
        self.declared = true;
        match self.err {
            0 => Ok(()),
            e => Err(e),
        }
    }

    /// Machine `index` of the table: its row of the keys table is at the same place (`patchkit pack` holds the table to `[[machine]]` of module.toml).
    fn declare_machine<C: CoreApi>(
        &mut self,
        core: &C,
        owner: u8,
        counts: DeclaredCounts,
        index: u32,
        machine: &DeclaredMachine,
    ) -> Result<(), i32> {
        let Some(m) = self.push_machine(index) else {
            return Err(self.err);
        };
        let mut e = 0;
        put_bytes(&mut self.machines[m].name, text(&machine.label), &mut e);
        put_bytes(
            &mut self.machines[m].short,
            text(&machine.short_label),
            &mut e,
        );
        self.fail(e);
        let page = self.named_page(m, &machine.label, &machine.short_label)?;

        // where each entry of the parameter table went in the collection
        let mut at = [NONE; MAX_PA];
        for i in 0..u32::from(counts.parameters) {
            let mut parameter = DeclaredParameter::EMPTY;
            given(core.declared_parameter(owner, i, &mut parameter))?;
            if parameter.unit_kind != unit_kind::MACHINE || parameter.unit != index {
                continue;
            }
            let Some(p) = self.push_param(page) else {
                return Err(self.err);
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
        for i in 0..u32::from(counts.pages) {
            let mut def = DeclaredPage::EMPTY;
            given(core.declared_page(owner, i, &mut def))?;
            if def.machine == index {
                self.declare_page(m, &def, &at)?;
            }
        }
        Ok(())
    }

    /// A page of machine `m` with its two names.
    fn named_page(&mut self, m: usize, name: &[u8], short: &[u8]) -> Result<usize, i32> {
        let Some(page) = self.push_page(m) else {
            return Err(self.err);
        };
        let mut e = 0;
        put_bytes(&mut self.pages[page].name, text(name), &mut e);
        put_bytes(&mut self.pages[page].short, text(short), &mut e);
        self.fail(e);
        Ok(page)
    }

    fn declare_param(&mut self, p: usize, parameter: &DeclaredParameter) {
        let q = &mut self.params[p];
        let mut e = 0;
        put_bytes(&mut q.name, text(&parameter.label), &mut e);
        put_bytes(&mut q.short, text(&parameter.short_label), &mut e);
        (q.min, q.max, q.def) = (parameter.min, parameter.max, parameter.def);
        // the range the load check keeps for every record: said here too, as a knob on the tune slot takes the stock row's range in place of its own
        if [q.min, q.max, q.def]
            .iter()
            .any(|&v| v as u32 > KNOB_WORD_MAX)
        {
            e = E_FORMAT;
        }
        q.row = u32::from(parameter.feel);
        q.role = u32::from(parameter.role);
        let flags = u32::from(parameter.flags);
        q.latched = flags & layout::PARAMETER_FLAG_LATCHED != 0;
        q.no_lfo = flags & layout::PARAMETER_FLAG_NO_LFO != 0;
        q.glyph = parameter.glyph;
        q.click = parameter.on_click;
        q.click_arg = parameter.arg;
        self.fail(e);
    }

    /// A canvas page of machine `m`; `at` is where the parameters its binds name went.
    fn declare_page(&mut self, m: usize, def: &DeclaredPage, at: &[u8]) -> Result<(), i32> {
        let page = self.named_page(m, &def.label, &def.short_label)?;
        let g = &mut self.pages[page];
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
        Ok(())
    }
}
