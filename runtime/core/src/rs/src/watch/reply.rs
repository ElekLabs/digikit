//! One reply of the DSP's diagnostics: the words, and the few the watch reads by name.
use super::beat::Beat;
use super::diag_link::DiagLink;
use dkrt_sdk::fault::{DIAG_HEARTBEAT, DIAG_MAGIC, DIAG_WORDS};
use dkrt_sdk::reply::UNKNOWN;

/// Words of the fault table.
pub(super) const D_FXLAST: usize = 24;
pub(super) const D_STEP: usize = 25;
const D_REC0: usize = 29;
/// Who runs now: the byte of the reply record (0: nothing of ours, or a service file that does not say).
pub(super) const D_WHO: usize = 30;
/// The breadcrumb: the last site the voice hook entered.
const D_CRUMB: usize = 14;
/// Words that count up while the DSP runs and so say nothing when they move: the two beats and the dispatch and return counts. The log writes the
/// diagnostics again only when another word changes.
const DIAG_COUNTERS: [usize; 8] = [1, 2, 15, 16, 26, 27, D_REC0, D_WHO];

/// The words of one reply, and how many of them the DSP side wrote.
#[derive(Clone, Copy)]
pub(crate) struct Reply {
    words: [u32; DIAG_WORDS],
    len: usize,
}

impl Reply {
    /// A reply with no words: what a stopped DSP's cleared record gives.
    pub(crate) const fn empty() -> Self {
        Reply {
            words: [0; DIAG_WORDS],
            len: 0,
        }
    }

    /// The newest reply of the link; `None` when it has none.
    pub(crate) fn read<L: DiagLink>(link: &L) -> Option<Reply> {
        let mut reply = Reply::empty();
        reply.len = link.read(&mut reply.words);
        if reply.len == 0 {
            None
        } else {
            Some(reply)
        }
    }

    pub(crate) fn words(&self) -> &[u32; DIAG_WORDS] {
        &self.words
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// Does the block carry the DSP's header word?
    pub(crate) fn has_header(&self) -> bool {
        self.words[0] & 0xffff == DIAG_MAGIC
    }

    /// The heartbeat as a `Beat`, when the reply has one.
    pub(crate) fn beat(&self) -> Option<Beat> {
        if self.len > DIAG_HEARTBEAT && self.has_header() {
            Some(Beat::new(self.words[DIAG_HEARTBEAT]))
        } else {
            None
        }
    }

    /// Whether the DSP's table is there: it sends one only while asked.
    pub(crate) fn has_table(&self) -> bool {
        self.words[D_CRUMB] != UNKNOWN
    }

    /// Who runs now.
    pub(crate) fn who(&self) -> u32 {
        self.words[D_WHO]
    }

    /// The voice hook's beat.
    pub(crate) fn voice_beat(&self) -> u32 {
        self.words[2]
    }

    /// The breadcrumb of the voice hook.
    pub(crate) fn crumb(&self) -> u32 {
        self.words[D_CRUMB]
    }

    /// Dispatches to registered machine types.
    pub(crate) fn dispatches(&self) -> u32 {
        self.words[15]
    }

    /// The module step the block tail copied into the record.
    pub(crate) fn step(&self) -> u32 {
        self.words[D_STEP]
    }

    /// The effect site's `last`.
    pub(crate) fn fx_last(&self) -> u32 {
        self.words[D_FXLAST]
    }

    /// Does this reply differ from `other` in a word that is not a counter?
    pub(crate) fn differs(&self, other: &[u32; DIAG_WORDS]) -> bool {
        let mut j = 0;
        while j < self.len {
            if !DIAG_COUNTERS.contains(&j) && self.words[j] != other[j] {
                return true;
            }
            j += 1;
        }
        false
    }
}
