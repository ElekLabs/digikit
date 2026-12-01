use crate::row::Row;
use crate::{
    PlatformTable, Quiet, ReaderClock, RowWriter, TableDesc, TableError, TableReport, TABLES_MAX,
};
use dkrt_abi::package::PackageId;

/// Every platform table of the image, found by name hash. The lifecycle drives these calls: vacate a consumer's rows, remove a service's rows, one sweep per UI pass, ask
/// whether a package is quiet.
pub struct PlatformTables<'a> {
    tables: [Option<PlatformTable<'a>>; TABLES_MAX],
}

impl<'a> PlatformTables<'a> {
    /// Binds a table for each descriptor over its row-state block. `DuplicateName` for a name twice, `Full` for more than [`TABLES_MAX`], and what [`PlatformTable::bind`] refuses.
    pub fn bind_all(
        tables: impl IntoIterator<Item = (TableDesc, &'a mut [Row])>,
    ) -> Result<PlatformTables<'a>, TableError> {
        let mut bound = [const { None }; TABLES_MAX];
        for (n, (desc, rows)) in tables.into_iter().enumerate() {
            if bound[..n]
                .iter()
                .flatten()
                .any(|t: &PlatformTable| t.desc().name() == desc.name())
            {
                return Err(TableError::DuplicateName);
            }
            *bound.get_mut(n).ok_or(TableError::Full)? = Some(PlatformTable::bind(desc, rows)?);
        }
        Ok(PlatformTables { tables: bound })
    }

    /// The place of the table `name` in the image's order (a handle names it).
    pub fn index_of(&self, name: u32) -> Option<usize> {
        self.tables
            .iter()
            .position(|t| t.as_ref().is_some_and(|t| t.desc().name() == name))
    }

    pub fn at(&self, index: usize) -> Option<&PlatformTable<'a>> {
        self.tables.get(index)?.as_ref()
    }

    pub fn at_mut(&mut self, index: usize) -> Option<&mut PlatformTable<'a>> {
        self.tables.get_mut(index)?.as_mut()
    }

    pub fn table(&self, name: u32) -> Option<&PlatformTable<'a>> {
        self.iter().find(|t| t.desc().name() == name)
    }

    pub fn table_mut(&mut self, name: u32) -> Option<&mut PlatformTable<'a>> {
        self.tables
            .iter_mut()
            .flatten()
            .find(|t| t.desc().name() == name)
    }

    /// Vacates the rows `c` leases in every table. Returns the rows vacated.
    pub fn vacate_consumer(&mut self, w: &mut impl RowWriter, c: PackageId) -> u32 {
        self.tables
            .iter_mut()
            .flatten()
            .map(|t| t.vacate_consumer(w, c))
            .sum()
    }

    /// Vacates the rows `owner` wrote in every table. Returns the rows vacated.
    pub fn remove_owner(
        &mut self,
        w: &mut impl RowWriter,
        clock: &impl ReaderClock,
        owner: PackageId,
    ) -> u32 {
        self.tables
            .iter_mut()
            .flatten()
            .map(|t| t.remove_owner(w, clock, owner))
            .sum()
    }

    /// One sweep of every table. Returns the rows freed.
    pub fn sweep(&mut self, w: &mut impl RowWriter, clock: &impl ReaderClock) -> u32 {
        self.tables
            .iter_mut()
            .flatten()
            .map(|t| t.sweep(w, clock))
            .sum()
    }

    /// Whether the rows `p` wrote are idle in every table: `Wait` if any table waits, else `Stuck` if any is stuck, else `Yes`.
    pub fn quiet(&self, p: PackageId) -> Quiet {
        let mut answer = Quiet::Yes;
        for t in self.iter() {
            match t.quiet(p) {
                Quiet::Wait => return Quiet::Wait,
                Quiet::Stuck => answer = Quiet::Stuck,
                Quiet::Yes => {}
            }
        }
        answer
    }

    /// `p` is gone with stuck rows: forgets it in every table. Returns the rows it named.
    pub fn abandon(&mut self, p: PackageId) -> u32 {
        self.tables.iter_mut().flatten().map(|t| t.abandon(p)).sum()
    }

    /// The report of each table, in image order.
    pub fn report(&self) -> impl Iterator<Item = TableReport> + '_ {
        self.iter().map(PlatformTable::report)
    }

    fn iter(&self) -> impl Iterator<Item = &PlatformTable<'a>> {
        self.tables.iter().flatten()
    }
}
