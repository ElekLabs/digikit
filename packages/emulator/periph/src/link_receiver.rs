//! The DSP end of the code channel: which chunks it takes and the acknowledgement that follows. The rules are those of
//! `runtime/platform/dsp-link/src/dsp/dsp-link.inc` (`_dl_hook`) for a DSP that works: a chunk is taken when its magic,
//! xid and check hold and its idx is the number taken so far; idx 0 with a new xid starts a transfer; END stops the
//! acknowledgements; a destination outside its window stops the transfer with status 3. [`Windows`] owns the destination
//! rule: window 0 and the stats control words are fixed, windows 1 and 2 are bounded by the row registries the image
//! linked (the image's own counts: 0 refuses every write, as the DSP does when no registry is bound).

use crate::link_chunk::{CHUNK_OVERHEAD_WORDS, Chunk, Tail};

/// Words of the slot block at the start of window 0 (`[dsp.slots] words` of `sdk/sdk.toml`): a chunk that starts in
/// them must end in them.
pub const SLOT_WORDS: u32 = 16;
/// Words of the control window (window 3): the stats words and the playhead's track.
const STATS_CONTROL_WORDS: u32 = 4;

pub const STATUS_RUNNING: u32 = 0;
pub const STATUS_DONE: u32 = 1;
pub const STATUS_RANGE: u32 = 3;

/// Whether a refused write is logged: with the DSPI diagnostic (`DIGI_DSPI_LOG`, docs/INSTRUMENTATION.md `--diag dspi`), the one switch for
/// DSPI traffic diagnostics; a test that probes refusals on purpose stays quiet.
fn refusal_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("DIGI_DSPI_LOG").is_some())
}

/// Words of one row of a registry window (windows 1 and 2).
const ROW_WORDS: u32 = 24;

/// The windows of the DSP's L2 a chunk can name and how far a write may reach into each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Windows {
    /// The window 0 size in words (`[digikit] dsp_area_bytes / 4`).
    pub area_words: u32,
    /// Rows of the registries bound to windows 1 and 2 in the image (`window1.count`, `window2.count`; 0: none).
    pub rows: [u32; 2],
}

impl Windows {
    /// Whether the write `c` stays inside its window (the DSP's `_dl_hook` limit check).
    fn fits(&self, c: &Chunk) -> bool {
        let end = c.off + c.n;
        match c.window {
            0 if c.off < SLOT_WORDS => end <= SLOT_WORDS,
            0 => end <= self.area_words,
            w @ (1 | 2) => end <= ROW_WORDS * self.rows[w as usize - 1],
            _ => end <= STATS_CONTROL_WORDS,
        }
    }
}

/// What the acknowledgement slot carries; `None` of it while no transfer is active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ack {
    pub xid: u32,
    pub cum: u32,
    pub status: u32,
    pub nerr: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Receiver {
    state: Ack,
}

impl Receiver {
    /// The acknowledgement now: `None` once the transfer ended (xid 0: the DSP stops acknowledging).
    pub fn ack(&self) -> Option<Ack> {
        (self.state.xid != 0).then_some(self.state)
    }

    /// The DSP's block hook sees one tail (or none). True when the chunk is one the DSP stores: its payload is then in the
    /// DSP's memory, and no other chunk is (a refused, resent, later, empty or bad-check chunk stores nothing).
    pub fn take(&mut self, chunk: Option<Chunk>, tail: Tail, windows: Windows) -> bool {
        let Some(c) = chunk else { return false };
        if c.xid == 0 {
            return false;
        }
        if c.xid != self.state.xid {
            // another transfer: only its first chunk starts it
            if c.end || c.idx != 0 {
                return false;
            }
            self.state = Ack {
                xid: c.xid,
                ..Ack::default()
            };
        }
        if c.end {
            self.state.xid = 0;
            return false;
        }
        if self.state.status >= 2 || c.idx != self.state.cum {
            return false; // a stopped transfer stays stopped; an old or a later chunk is ignored
        }
        if c.n as usize > tail.words - CHUNK_OVERHEAD_WORDS || !windows.fits(&c) {
            self.state.status = STATUS_RANGE;
            if refusal_log() {
                eprintln!(
                    "dsp link: refused a write (status 3) xid {} idx {}: window {} word {} + {} words (area {} words, window rows {:?}, {} payload words fit a chunk)",
                    c.xid,
                    c.idx,
                    c.window,
                    c.off,
                    c.n,
                    windows.area_words,
                    windows.rows,
                    tail.words - CHUNK_OVERHEAD_WORDS
                );
            }
            return false;
        }
        // an empty chunk (dl_send sends none): the DSP reads its check word through a register that only a payload sets, so
        // it counts every one as bad (measured against the SHARC+ peer, finding 190)
        if !c.check_ok || c.n == 0 {
            self.state.nerr += 1;
            return false;
        }
        self.state.cum += 1;
        if c.last {
            self.state.status = STATUS_DONE;
        }
        true
    }

    /// The count of chunks taken, for a snapshot.
    pub fn state(&self) -> Ack {
        self.state
    }
    pub fn restore(&mut self, state: Ack) {
        self.state = state;
    }
}

#[cfg(test)]
mod tests;
