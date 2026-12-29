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
mod tests {
    use super::*;

    fn part(skip: usize, take: usize) -> Part {
        Part { skip, take }
    }

    #[test]
    fn a_page_runs_on_into_the_next_section() {
        assert_eq!(parts([3, 0, 5], 0, 4), [part(0, 3), part(0, 0), part(0, 1)]);
        assert_eq!(parts([3, 0, 5], 4, 4), [part(3, 0), part(0, 0), part(1, 4)]);
        assert_eq!(parts([3, 0, 5], 7, 4), [part(3, 0), part(0, 0), part(4, 1)]);
        assert_eq!(parts([3, 0, 5], 9, 4), [part(3, 0), part(0, 0), part(5, 0)]);
    }
}
