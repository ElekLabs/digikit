//! What a step of the work says happened, for the root to pass on to the owner that shows it.
use super::scan::ScanResult;

/// The end of a piece of work that changes what the Project Manager shows.
pub enum Outcome<'a> {
    /// The listing of the whole folder ended: the slots (one bit each) that have a file.
    Listed([u8; 16]),
    /// Work ended that left `slot` with a file (`has_file`) or none.
    File { slot: u32, has_file: bool },
    /// The scan for a read of another project ended with this result.
    Peeked(ScanResult<'a>),
    /// The scan for a read of another project was refused or failed.
    PeekFailed,
}
