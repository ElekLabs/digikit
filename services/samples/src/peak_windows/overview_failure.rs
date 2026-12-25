//! `OverviewFailure`: the overview that could not be counted. A page asks for its overview on every draw, so the job is not started
//! again for the same entry and token: the next ask hears the error. A loaded entry has another token, so a replaced file is counted
//! again once the entry is loaded again. A busy store is no failure of the entry and is not kept.

use super::peak_job::Key;

/// The key of the overview and the error its job ended with. One, as there is one page on screen.
pub(super) struct OverviewFailure(Option<(Key, i32)>);

impl OverviewFailure {
    pub(super) const fn new() -> Self {
        OverviewFailure(None)
    }

    #[cfg(test)]
    pub(super) fn is_kept(&self) -> bool {
        self.0.is_some()
    }

    pub(super) fn keep(&mut self, key: Key, error: i32) {
        self.0 = Some((key, error));
    }

    /// The error of the overview `key`, if that is the one that failed.
    pub(super) fn of(&self, key: &Key) -> Option<i32> {
        match &self.0 {
            Some((kept, error)) if kept == key => Some(*error),
            _ => None,
        }
    }

    /// Client `client` went away.
    pub(super) fn forget_client(&mut self, client: u32) {
        if self
            .0
            .as_ref()
            .is_some_and(|(kept, _)| kept.client == client)
        {
            self.0 = None;
        }
    }
}
