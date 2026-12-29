//! Sample ranges of a recording.

use std::ops::Range;

/// The parts of `ranges` outside all of `excluded`, for onsets that a recording holds on purpose.
pub fn without(ranges: &[Range<usize>], excluded: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut out = ranges.to_vec();
    for cut in excluded {
        out = out
            .into_iter()
            .flat_map(|r| {
                [r.start..r.end.min(cut.start), r.start.max(cut.end)..r.end]
                    .into_iter()
                    .filter(|part| part.start < part.end)
            })
            .collect();
    }
    out
}
