//! `WindowResult`: how the last window ended, with its columns. It is kept apart from the job's cell, so an overview counted afterwards
//! takes the cell and not the columns a page has still to read. One window, as there is one request: asking another window forgets it.

use super::peak_job::Key;
use super::window_ask::WINDOW_MAX;
use crate::pool::answer::Answer;
use core::ptr::addr_of_mut;

pub(super) struct WindowResult {
    /// The window the result is of, and what its job ended with (0: `pairs` holds its columns).
    ended: Option<(Key, i32)>,
    pairs: [[i16; 2]; WINDOW_MAX],
}

impl WindowResult {
    pub(super) const fn new() -> Self {
        WindowResult {
            ended: None,
            pairs: [[0; 2]; WINDOW_MAX],
        }
    }

    /// Make the empty result in place.
    ///
    /// # Safety
    /// `p` is writable for a `WindowResult`.
    pub(super) unsafe fn init(p: *mut Self) {
        addr_of_mut!((*p).ended).write(None);
        addr_of_mut!((*p).pairs)
            .cast::<i16>()
            .write_bytes(0, 2 * WINDOW_MAX);
    }

    /// What the job of the kept window ended with.
    #[cfg(test)]
    pub(super) fn ended(&self) -> Option<i32> {
        self.ended.as_ref().map(|(_, status)| *status)
    }

    /// The job of window `key` ended with `status`; `pairs` are its columns when that is 0 (none otherwise).
    pub(super) fn keep(&mut self, key: Key, status: i32, pairs: &[[i16; 2]]) {
        self.pairs[..pairs.len()].copy_from_slice(pairs);
        self.ended = Some((key, status));
    }

    /// The answer of a call that asks `key`, when this is its result: the columns, copied to `out`, or the error.
    ///
    /// # Safety
    /// `out` holds the columns of the request (4 bytes each).
    pub(super) unsafe fn answer(&self, key: &Key, out: Answer) -> Option<i32> {
        let (kept, status) = self.ended.as_ref()?;
        if kept != key {
            return None;
        }
        if *status != 0 {
            return Some(*status);
        }
        out.take(self.pairs.as_ptr().cast(), key.columns as usize * 4);
        Some(key.columns as i32)
    }

    /// A window of `key` is asked: the result of another one is forgotten.
    pub(super) fn keep_only(&mut self, key: &Key) {
        if self.ended.as_ref().is_some_and(|(kept, _)| kept != key) {
            self.ended = None;
        }
    }

    /// Client `client` went away.
    pub(super) fn forget_client(&mut self, client: u32) {
        if self
            .ended
            .as_ref()
            .is_some_and(|(kept, _)| kept.client == client)
        {
            self.ended = None;
        }
    }
}
