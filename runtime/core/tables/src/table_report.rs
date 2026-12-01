/// The state of one table, for the MEMORY page and the report: what the rows are doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableReport {
    pub name: u32,
    pub capacity: u16,
    pub leased: u16,
    pub held: u16,
    pub retiring: u16,
    /// Rows lost until restart.
    pub stuck: u16,
}
