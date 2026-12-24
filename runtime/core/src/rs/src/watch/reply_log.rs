//! The log of the DSP's replies: a full set when it changes in a word other than a counter, and at least every ten seconds; the loaded modules for a stop.
use super::deadline::Deadline;
use super::reply::Reply;
use crate::dlog::{ev, word_of, INFO};
use crate::hooks;
use dkrt_sdk::fault::DIAG_WORDS;
use dkrt_sdk::*;

/// A set is logged at the first poll, when a word other than a counter changes, and at least every ten seconds (blocks).
const DIAG_LOG_EVERY: u32 = 15000;

/// What was logged last, for the change test.
pub(crate) struct ReplyLog {
    next: Deadline,
    /// A full set has been logged (the first poll logs one).
    logged: bool,
    words: [u32; DIAG_WORDS],
}

impl ReplyLog {
    pub(crate) const fn new() -> Self {
        ReplyLog {
            next: Deadline::at(0),
            logged: false,
            words: [0; DIAG_WORDS],
        }
    }

    /// `reply` came at block `now`: log it raw (information) when it is the first, when a word other than a counter changed, or when ten seconds have passed.
    pub(crate) unsafe fn note(&mut self, reply: &Reply, now: u32) {
        if !self.logged || reply.differs(&self.words) || self.next.is_due(now) {
            self.logged = true;
            self.words = *reply.words();
            self.next = Deadline::after(now, DIAG_LOG_EVERY);
            log_words(reply.words(), reply.len(), INFO);
        }
    }
}

/// Log a reply raw, four words to an event: argument 0 is the count and the chunk.
pub(crate) unsafe fn log_words(buf: &[u32; DIAG_WORDS], n: usize, flags: u16) {
    let mut c = 0;
    while c * 4 < n {
        let mut a = [(n as u32) << 8 | c as u32, 0, 0, 0, 0];
        let mut j = 0;
        while j < 4 {
            if c * 4 + j < n {
                a[1 + j] = buf[c * 4 + j];
            }
            j += 1;
        }
        ev(logk::DSP_DIAG, flags, a);
        c += 1;
    }
}

/// The loaded modules, one event each (`logk::MOD_LIST`, an error event when the DSP stopped): index, whether it has a tick, 12 bytes of name.
pub(crate) unsafe fn list_modules() {
    let mut i = 0;
    while i < dkrt_abi::REC_CEIL {
        if let Some(m) = crate::module_entries::ModuleEntries::loaded(i) {
            ev(
                logk::MOD_LIST,
                logk::F_ERROR,
                [
                    i as u32,
                    hooks::module_has_tick(i) as u32,
                    word_of(m.name.as_ptr(), 0, 32),
                    word_of(m.name.as_ptr(), 4, 32),
                    word_of(m.name.as_ptr(), 8, 32),
                ],
            );
        }
        i += 1;
    }
}
