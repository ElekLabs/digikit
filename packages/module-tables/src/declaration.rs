//! [`Declaration`]: the four declaration tables of one module, read on demand from its image. Nothing is copied and no module code runs.

use crate::{
    EffectDef, Entry, Fault, MachineDef, Memory, PageDef, ParameterDef, Problem, Rule, Table,
    TableKind,
};

/// How one entry of a table is decoded: the value, or the field that does not read and why.
type Decode<'m, M, T> = fn(&'m M, &Entry) -> Result<T, (u32, Fault)>;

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

    pub fn machine(&self, i: u32) -> Result<MachineDef<'m>, Problem> {
        self.read(TableKind::Machines, i, MachineDef::read)
    }

    pub fn effect(&self, i: u32) -> Result<EffectDef<'m>, Problem> {
        self.read(TableKind::Effects, i, EffectDef::read)
    }

    pub fn parameter(&self, i: u32) -> Result<ParameterDef<'m>, Problem> {
        self.read(TableKind::Parameters, i, ParameterDef::read)
    }

    pub fn page(&self, i: u32) -> Result<PageDef<'m>, Problem> {
        self.read(TableKind::Pages, i, PageDef::read)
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

    /// Entry `i` (under the count) of the table of `kind`, decoded by `decode`.
    fn read<T>(&self, kind: TableKind, i: u32, decode: Decode<'m, M, T>) -> Result<T, Problem> {
        decode(self.memory, &self.table(kind).entry(i)).map_err(|(field, fault)| Problem {
            table: kind,
            entry: i,
            rule: Rule::Unreadable(field, fault),
        })
    }
}
