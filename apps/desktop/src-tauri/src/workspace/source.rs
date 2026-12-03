//! Where `persist` can find a blob it must write: a capture, a location (the working folder, the folder a Save As copies from), or one file
//! the caller holds (the card just built).
use super::{blob::Blob, capture::Capture, location::Location};
use std::path::PathBuf;

pub(super) enum Source<'a> {
    Capture(&'a Capture),
    Location(&'a Location),
    /// One blob held as a file of the caller's.
    Held(Blob, PathBuf),
    /// A blob held as files of the caller's, one per part (a snapshot staged from the controller's store).
    Files(Blob, Vec<PathBuf>),
}

impl Source<'_> {
    /// The places of `blob` here, in the order of its parts.
    pub(super) fn find(&self, blob: &Blob) -> Option<Vec<PathBuf>> {
        match self {
            Self::Capture(capture) => capture.find(blob),
            Self::Location(location) => location.find(blob),
            Self::Held(held, path) => (held == blob).then(|| vec![path.clone()]),
            Self::Files(held, paths) => (held == blob).then(|| paths.clone()),
        }
    }
}
