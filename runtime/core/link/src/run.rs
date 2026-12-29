//! A live run: consecutive words of a window that go in one transfer, the newest of each. The DSP reads the words of one run together or not at all: a run fits one
//! chunk of `core/dsp-link`, and the chunk is copied in the block tail, after the effects of the block ran (runtime/platform/dsp-link).
//!
//! `Run` is one entry of the table; the `Link` methods here are the live-value verbs for runs.
use crate::*;

#[derive(Clone, Copy)]
pub(crate) struct Run {
    used: bool,
    dirty: bool,
    has_conf: bool,
    failed: bool,
    win: u8,
    hold: u8,
    tries: u8,
    len: u8,
    word: u32,
    ver: u16,
    words: [u32; RUN_WORDS],
    conf: [u32; RUN_WORDS],
}

pub(crate) const RUN0: Run = Run {
    used: false,
    dirty: false,
    has_conf: false,
    failed: false,
    win: 0,
    hold: 0,
    tries: 0,
    len: 0,
    word: 0,
    ver: 0,
    words: [0; RUN_WORDS],
    conf: [0; RUN_WORDS],
};

impl Run {
    /// The place of `slot` in the run.
    fn place(&self, slot: Slot) -> Option<usize> {
        let at = slot.word.wrapping_sub(self.word);
        (self.used && self.win == slot.win && at < u32::from(self.len)).then_some(at as usize)
    }
}

/// The bytes of the buffer of a transfer that is not in a request: a word, an owned write or a run.
pub(crate) const BUF_BYTES: usize = RUN_WORDS * 4;
const _: () = assert!(BUF_BYTES >= OWNED_MAX);
/// The entries one round of the live values looks at: the words, then the runs.
pub(crate) const LIVE_ROUND: usize = SLOT_MAX + RUN_MAX;

impl<T: Transport> Link<T> {
    /// Set the live values of the `words.len()` words from `slot` (1 to `RUN_WORDS`): they are sent in one transfer. The same words again change nothing. A run is
    /// named by its first word.
    pub fn set_run(&mut self, slot: Slot, words: &[u32]) {
        if slot.win >= WIN_RESERVED || words.is_empty() || words.len() > RUN_WORDS {
            return;
        }
        let mut free = RUN_MAX;
        let mut at = RUN_MAX;
        let mut i = 0;
        while i < RUN_MAX {
            let r = &self.runs[i];
            if r.used && r.win == slot.win && r.word == slot.word {
                at = i;
            } else if !r.used && free == RUN_MAX {
                free = i;
            }
            i += 1;
        }
        if at == RUN_MAX {
            if free == RUN_MAX {
                return;
            }
            at = free;
            self.runs[at] = Run {
                used: true,
                win: slot.win,
                word: slot.word,
                ..RUN0
            };
        }
        let r = &mut self.runs[at];
        let mut changed = usize::from(r.len) != words.len();
        let mut i = 0;
        while i < words.len() {
            changed |= r.words[i] != words[i];
            r.words[i] = words[i];
            i += 1;
        }
        if changed {
            r.len = words.len() as u8;
            r.ver = r.ver.wrapping_add(1);
            r.dirty = true;
        }
    }

    /// The words of the runs, as `live_words` lists them.
    #[cfg(any(test, feature = "fake"))]
    pub(crate) fn run_words(&self) -> impl Iterator<Item = (u32, u32, u32, bool)> + '_ {
        self.runs.iter().filter(|r| r.used).flat_map(|r| {
            (0..usize::from(r.len))
                .map(move |i| (r.win as u32, r.word + i as u32, r.words[i], r.dirty))
        })
    }

    pub(crate) fn run_confirmed(&self, slot: Slot) -> Option<u32> {
        let mut i = 0;
        while i < RUN_MAX {
            let r = &self.runs[i];
            if let Some(at) = r.place(slot) {
                return r.has_conf.then(|| r.conf[at]);
            }
            i += 1;
        }
        None
    }

    pub(crate) fn run_dirty(&self, slot: Slot) -> bool {
        let mut i = 0;
        while i < RUN_MAX {
            if self.runs[i].place(slot).is_some() {
                return self.runs[i].dirty;
            }
            i += 1;
        }
        false
    }

    pub(crate) fn forget_runs(&mut self, win: u32, first: u32, count: u32) {
        let mut i = 0;
        while i < RUN_MAX {
            let r = &mut self.runs[i];
            if r.used && r.win as u32 == win && r.word >= first && r.word - first < count {
                r.used = false;
            }
            i += 1;
        }
    }

    pub(crate) fn restart_runs(&mut self) {
        let mut i = 0;
        while i < RUN_MAX {
            let r = &mut self.runs[i];
            if r.used {
                r.dirty = true;
                r.has_conf = false;
                r.hold = 0;
            }
            i += 1;
        }
    }

    /// One pass of the pump: a run that failed waits one pass less.
    pub(crate) fn age_runs(&mut self) {
        let mut i = 0;
        while i < RUN_MAX {
            if self.runs[i].hold > 0 {
                self.runs[i].hold -= 1;
            }
            i += 1;
        }
    }

    pub(crate) fn run_ready(&self, i: usize) -> bool {
        let r = &self.runs[i];
        r.used && r.dirty && r.hold == 0
    }

    /// Send run `i`; true when the link took it. Its words stay in `buf` until the transfer is settled.
    pub(crate) unsafe fn send_run(&mut self, i: usize) -> bool {
        let r = self.runs[i];
        let n = usize::from(r.len);
        let mut w = 0;
        while w < n {
            self.buf[4 * w..4 * w + 4].copy_from_slice(&r.words[w].to_le_bytes());
            w += 1;
        }
        let ok = self
            .t
            .send(r.win as u32, r.word, self.buf.as_ptr(), 4 * n as u32);
        if ok == Sent::Accepted {
            if r.failed {
                self.t.event(
                    EV_RESEND,
                    [(SLOT_MAX + i) as u32, r.ver as u32, r.tries as u32 + 1, 0],
                );
                self.runs[i].tries = r.tries.saturating_add(1);
            }
            self.flight = Flight {
                kind: F_RUN,
                idx: i as u8,
                win: r.win,
                ver: r.ver,
                word: r.word,
                value: n as u32,
            };
            return true;
        }
        if ok == Sent::Hard {
            self.runs[i].hold = HOLD;
            self.stats.live_errors += 1;
        }
        false
    }

    /// The transfer of a run ended. `flight` is taken by the caller, so it is read from `f`.
    pub(crate) fn settle_run(&mut self, f: Flight, ok: bool, code: u32) {
        let i = f.idx as usize;
        let r = &mut self.runs[i];
        if !r.used || r.win != f.win || r.word != f.word {
            return; // the run was forgotten while its write was on the wire
        }
        if ok {
            let mut w = 0;
            while w < f.value as usize {
                let b = &self.buf[4 * w..4 * w + 4];
                r.conf[w] = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                w += 1;
            }
            r.has_conf = true;
            if r.ver == f.ver {
                r.dirty = false;
            }
            r.failed = false;
            r.tries = 0;
            self.stats.live_sent += 1;
            self.t.event(
                EV_LIVE,
                [(SLOT_MAX + i) as u32, f.ver as u32, f.win as u32, f.word],
            );
        } else {
            r.hold = HOLD;
            r.failed = true;
            self.stats.live_errors += 1;
            let id = (SLOT_MAX + i) as u32;
            self.t.event(EV_ERROR, [0xff, 0x8000 | id, code, id]);
        }
    }
}
