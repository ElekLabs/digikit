//! [`Declaration`]: the four declaration tables of one module, read on demand from its image. Nothing is copied and no module code runs.

use crate::row::{Field, Row};
use crate::{effect_def, machine_def, page_def, parameter_def};
use crate::{
    EffectDef, Identity, MachineDef, Memory, PageDef, ParameterDef, Problem, Rule, Table, TableKind,
};

/// The fields of an entry of the table of `kind`.
pub(crate) fn fields(kind: TableKind) -> &'static [Field] {
    match kind {
        TableKind::Machines => &machine_def::FIELDS,
        TableKind::Effects => &effect_def::FIELDS,
        TableKind::Parameters => &parameter_def::FIELDS,
        TableKind::Pages => &page_def::FIELDS,
    }
}

pub struct Declaration<'m, M: Memory> {
    memory: &'m M,
    machines: Table,
    effects: Table,
    parameters: Table,
    pages: Table,
}

impl<'m, M: Memory> Declaration<'m, M> {
    /// The declaration with these tables, found by [`Table::read`]; [`Table::NONE`] for one the module does not have.
    pub fn new(
        memory: &'m M,
        machines: Table,
        effects: Table,
        parameters: Table,
        pages: Table,
    ) -> Self {
        Declaration {
            memory,
            machines,
            effects,
            parameters,
            pages,
        }
    }

    pub fn is_empty(&self) -> bool {
        [self.machines, self.effects, self.parameters, self.pages]
            .iter()
            .all(|t| t.count() == 0)
    }

    pub fn count(&self, kind: TableKind) -> u32 {
        self.table(kind).count()
    }

    pub fn machine(&self, i: u32) -> Result<MachineDef<'m, M>, Problem> {
        let row = self.row(TableKind::Machines, i)?;
        Ok(MachineDef(Identity(row)))
    }

    pub fn effect(&self, i: u32) -> Result<EffectDef<'m, M>, Problem> {
        let row = self.row(TableKind::Effects, i)?;
        Ok(EffectDef(Identity(row)))
    }

    pub fn parameter(&self, i: u32) -> Result<ParameterDef<'m, M>, Problem> {
        self.row(TableKind::Parameters, i).map(ParameterDef)
    }

    pub fn page(&self, i: u32) -> Result<PageDef<'m, M>, Problem> {
        self.row(TableKind::Pages, i).map(PageDef)
    }

    pub(crate) fn memory(&self) -> &'m M {
        self.memory
    }

    fn table(&self, kind: TableKind) -> Table {
        match kind {
            TableKind::Machines => self.machines,
            TableKind::Effects => self.effects,
            TableKind::Parameters => self.parameters,
            TableKind::Pages => self.pages,
        }
    }

    /// Entry `i` (under the count) of the table of `kind`.
    fn row(&self, kind: TableKind, i: u32) -> Result<Row<'m, M>, Problem> {
        Row::read(self.memory, &self.table(kind).entry(i), fields(kind)).map_err(
            |(field, fault)| Problem {
                table: kind,
                entry: i,
                rule: Rule::Unreadable(field, fault),
            },
        )
    }
}
