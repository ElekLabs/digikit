use crate::{
    PlatformTable, Quiet, ReaderClock, RowWriter, TableDesc, TableError, TableReport, TABLES_MAX,
};
use dkrt_abi::package::PackageId;

/// Every platform table of the image, found by name hash. The lifecycle drives these calls: vacate a consumer's rows, vacate the holder's, one sweep per UI pass, ask whether a package is quiet.
pub struct PlatformTables {
    tables: [Option<PlatformTable>; TABLES_MAX],
}

impl PlatformTables {
    /// Binds a table for each descriptor. `DuplicateName` for a name twice, `Full` for more than [`TABLES_MAX`].
    pub fn bind_all(descs: &[TableDesc]) -> Result<PlatformTables, TableError> {
        let mut tables = [const { None }; TABLES_MAX];
        for (n, d) in descs.iter().enumerate() {
            if descs[..n].iter().any(|e| e.name() == d.name()) {
                return Err(TableError::DuplicateName);
            }
            *tables.get_mut(n).ok_or(TableError::Full)? = Some(PlatformTable::bind(*d));
        }
        Ok(PlatformTables { tables })
    }

    /// Makes `holder` the one provider of table `name`. `Missing` when the image has no such table, `Held` when another provider has it.
    pub fn open(&mut self, name: u32, holder: PackageId) -> Result<(), TableError> {
        self.table_mut(name)
            .ok_or(TableError::Missing)?
            .open(holder)
    }

    pub fn table(&self, name: u32) -> Option<&PlatformTable> {
        self.iter().find(|t| t.desc().name() == name)
    }

    pub fn table_mut(&mut self, name: u32) -> Option<&mut PlatformTable> {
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

    /// Vacates every row of the tables `holder` holds, and ends the holding. Returns the rows vacated.
    pub fn vacate_holder(&mut self, w: &mut impl RowWriter, holder: PackageId) -> u32 {
        self.tables
            .iter_mut()
            .flatten()
            .filter(|t| t.holder() == Some(holder))
            .map(|t| t.vacate_holder(w))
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

    /// Whether the rows `p` left are idle in every table: `Wait` if any table waits, else `Stuck` if any is stuck, else `Yes`.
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

    fn iter(&self) -> impl Iterator<Item = &PlatformTable> {
        self.tables.iter().flatten()
    }
}
