//! Which rows of each section one page of the whole list takes.

/// The rows of one section that are on the page: `take` of them, after the first `skip`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Part {
    pub(super) skip: usize,
    pub(super) take: usize,
}

/// `offset` and `limit` count over the sections one after the other.
pub(super) fn parts<const N: usize>(counts: [usize; N], offset: usize, limit: usize) -> [Part; N] {
    let mut before = offset;
    let mut left = limit;
    counts.map(|count| {
        let skip = before.min(count);
        let take = (count - skip).min(left);
        before -= skip;
        left -= take;
        Part { skip, take }
    })
}

#[cfg(test)]
mod tests;
