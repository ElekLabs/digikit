//! `BuildError`: why a chain table is not a chain.

/// The invariant that [`Chain::build`](crate::Chain::build) found broken. `kind` is `"bus"`, `"stage"` or `"site"`; ids are those of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildError<'a> {
    /// A frame count of 0.
    NoFrames,
    /// More buses, stages or sites than the chain holds.
    TooMany { kind: &'static str },
    /// More rows in the pool than [`MAX_SLOTS`](crate::MAX_SLOTS).
    TooManySlots,
    /// Two entries of one kind share an id.
    DuplicateId { kind: &'static str, id: &'a str },
    /// A stage or site names a bus that is not in the table.
    UnknownBus { by: &'a str, bus: &'a str },
    /// A site names a stage that is not in the table.
    UnknownStage { site: &'a str, stage: &'a str },
    /// A stage reads a bus that no earlier stage writes.
    ReadsUnwritten { stage: &'a str, bus: &'a str },
    /// A site sees a bus its stage neither reads nor writes.
    SiteBusNotOnStage { site: &'a str, bus: &'a str },
    /// A track site is not on a `lanes` bus.
    TrackSiteNotLanes { site: &'a str },
    /// More send rows than rows in the pool.
    SendExceedsTotal,
}
