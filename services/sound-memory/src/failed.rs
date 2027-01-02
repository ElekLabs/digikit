//! `Failed`: why a fill ended without its bytes. The fill says it; the regions turn it into the state of the region.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failed {
    /// Nobody waits for the fill any more.
    Cancelled,
    /// The source could not read, or named a page outside its region.
    Read,
    /// The DSP rejected a page's tag.
    Rejected,
    /// The DSP did not answer in time, or reported another error.
    NoAnswer,
    /// The receiver is dead: no later fill can work until a boot.
    Dead,
}
