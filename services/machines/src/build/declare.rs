//! `Build::declare`: the collection of a module that declares its machines in tables (`dk_module_machines`, `dk_module_parameters`, `dk_module_pages`), filled from the checked
//! declaration as the builder calls fill it, so that both reach the rows by one lowering. No module code runs and no device fact is read here.
//!
//! The order of the table is the order of the DSP words. Each machine gets its knob page, made from its parameters: the page's name and tab are the machine's two labels. Its
//! canvas pages follow in table order, and each encoder of a page holds what the entry of that encoder says.
use super::*;
use crate::module_records::record_rules::KNOB_WORD_MAX;
use dkrt_sdk::declaration as layout;
use dkrt_sdk::{E_DECL_TWICE, E_FORMAT};
use dkrt_svc_rows::builder::put_bytes;
use module_tables::{
    Declaration, DeclaredModule, MachineDef, Memory, PageDef, ParameterDef, TableKind,
};

/// No place in the collection.
const NONE: u8 = u8::MAX;

impl Build {
    /// The commit's look at the module's tables: the collection of a module that declares machines is filled from them, before anything else reads it. `E_DECL_TWICE` when its
    /// `init` also made builder calls of the machines, `E_FORMAT` for tables that do not read or do not pass the check. A module with no table of machines keeps its collection.
    /// Safe to repeat.
    pub fn take_tables(&mut self, module: &DeclaredModule<'_>) -> Result<(), i32> {
        if self.declared {
            return Ok(());
        }
        let declaration = module.declaration().map_err(|_| E_FORMAT)?;
        if declaration.count(TableKind::Machines) == 0 {
            return Ok(());
        }
        if !self.is_empty() {
            return Err(E_DECL_TWICE);
        }
        // the packer checked them; the device checks again, as a file may be damaged or made by hand
        module_tables::check(&declaration).map_err(|_| E_FORMAT)?;
        self.declare(&declaration)?;
        self.declared = true;
        Ok(())
    }

    /// Fill the collection from `declaration`, which `module_tables::check` accepted. A refusal is kept as the collection's error (the commit reports it) and is returned.
    pub fn declare<M: Memory>(&mut self, declaration: &Declaration<'_, M>) -> Result<(), i32> {
        for i in 0..declaration.count(TableKind::Machines) {
            let machine = declaration.machine(i).map_err(|_| E_FORMAT)?;
            self.declare_machine(declaration, i, &machine)?;
        }
        match self.err {
            0 => Ok(()),
            e => Err(e),
        }
    }

    /// Machine `index` of the table: its row of the keys table is at the same place (`patchkit pack` holds the table to `[[machine]]` of module.toml).
    fn declare_machine<M: Memory>(
        &mut self,
        declaration: &Declaration<'_, M>,
        index: u32,
        machine: &MachineDef<'_>,
    ) -> Result<(), i32> {
        let identity = machine.identity();
        let Some(m) = self.push_machine(index) else {
            return Err(self.err);
        };
        let mut e = 0;
        put_bytes(&mut self.machines[m].name, identity.label(), &mut e);
        put_bytes(&mut self.machines[m].short, identity.short_label(), &mut e);
        let Some(page) = self.push_page(m) else {
            return Err(self.err);
        };
        put_bytes(&mut self.pages[page].name, identity.label(), &mut e);
        put_bytes(&mut self.pages[page].short, identity.short_label(), &mut e);
        self.fail(e);

        // where each entry of the parameter table went in the collection
        let mut at = [NONE; MAX_PA];
        let count = declaration.count(TableKind::Parameters);
        if count as usize > MAX_PA {
            return Err(E_FORMAT);
        }
        for i in 0..count {
            let parameter = declaration.parameter(i).map_err(|_| E_FORMAT)?;
            if parameter.unit() != Some(identity.id()) {
                continue;
            }
            let Some(p) = self.push_param(page) else {
                return Err(self.err);
            };
            at[i as usize] = p as u8;
            self.declare_param(p, &parameter);
        }
        // the pairs name ids: every parameter of the machine is in the collection now
        for i in 0..count {
            let parameter = declaration.parameter(i).map_err(|_| E_FORMAT)?;
            let (Some(lower), upper) = (parameter.above(), at[i as usize]) else {
                continue;
            };
            if upper == NONE {
                continue;
            }
            for j in 0..count {
                let other = declaration.parameter(j).map_err(|_| E_FORMAT)?;
                if other.id() == lower && at[j as usize] != NONE {
                    self.bind_pair(at[j as usize] as usize, upper as usize, parameter.min_gap());
                }
            }
        }
        for i in 0..declaration.count(TableKind::Pages) {
            let def = declaration.page(i).map_err(|_| E_FORMAT)?;
            if def.unit() == identity.id() {
                self.declare_page(m, &def, &at)?;
            }
        }
        Ok(())
    }

    fn declare_param(&mut self, p: usize, parameter: &ParameterDef<'_>) {
        let q = &mut self.params[p];
        let mut e = 0;
        put_bytes(&mut q.name, parameter.label(), &mut e);
        put_bytes(&mut q.short, parameter.short_label(), &mut e);
        (q.min, q.max, q.def) = (parameter.min(), parameter.max(), parameter.def());
        // the range the load check keeps for every record: said here too, as a knob on the tune slot takes the stock row's range in place of its own
        if [q.min, q.max, q.def]
            .iter()
            .any(|&v| v as u32 > KNOB_WORD_MAX)
        {
            e = E_FORMAT;
        }
        q.row = u32::from(parameter.feel());
        q.role = u32::from(parameter.role());
        let flags = u32::from(parameter.flags());
        q.latched = flags & layout::PARAMETER_FLAG_LATCHED != 0;
        q.no_lfo = flags & layout::PARAMETER_FLAG_NO_LFO != 0;
        q.glyph = parameter.glyph().unwrap_or(0);
        q.click = parameter.on_click().unwrap_or(0);
        q.click_arg = parameter.arg().unwrap_or(0);
        self.fail(e);
    }

    /// A canvas page of machine `m`; `at` is where the parameters its binds name went.
    fn declare_page(&mut self, m: usize, def: &PageDef<'_>, at: &[u8]) -> Result<(), i32> {
        let Some(page) = self.push_page(m) else {
            return Err(self.err);
        };
        let g = &mut self.pages[page];
        let mut e = 0;
        put_bytes(&mut g.name, def.label(), &mut e);
        put_bytes(&mut g.short, def.short_label(), &mut e);
        g.canvas = true;
        g.flags = def.flags();
        g.draw = def.draw().unwrap_or(0);
        g.input = def.input().unwrap_or(0);
        g.arg = def.arg().unwrap_or(0);
        self.fail(e);
        for (encoder, bind) in def.binds().iter().enumerate() {
            let value = match u32::from(bind.kind()) {
                layout::BIND_PARAM => match at.get(bind.index() as usize) {
                    Some(&p) if p != NONE => u32::from(p),
                    _ => return Err(E_FORMAT),
                },
                layout::BIND_LOCAL => u32::from(bind.index()),
                _ => continue,
            };
            self.bind_at(page, u32::from(bind.kind()), value, encoder as u32);
        }
        Ok(())
    }
}
