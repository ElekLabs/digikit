//! The refusal cases of the shadow comparison. A session's own transfers are all well formed, so the DSP's refusals (a write
//! past a window, a window without a registry, a bad check word) never show in it. With `DIGI_LINK_SHADOW_PROBE=1` the
//! shadow, once the runtime's tail has been idle for a while, writes crafted chunks into the tail of the frames it passes to both
//! peers; the real DSP and the responder answer them and the ack slots are compared like any other byte. Every chunk
//! carries no payload, or one that the DSP refuses or drops, so nothing is written into the DSP's windows.

use periph::dsp_frame::put_word;
use periph::link_chunk::{CHUNK_OVERHEAD_WORDS, Chunk};
use periph::link_peer::LinkGeometry;
use periph::link_receiver::SLOT_WORDS;
use std::collections::VecDeque;

/// Frames the runtime's tail must stay idle before the probe starts, and the idle frames after each injected chunk (the
/// acknowledgement follows its chunk by two frames).
const QUIET_FRAMES: u32 = 300;
const SETTLE_FRAMES: usize = 4;
/// Row words of windows 1 and 2.
const ROW_WORDS: u32 = 24;

struct Step {
    chunk: Chunk,
    payload: Vec<u32>,
    bad_check: bool,
}

pub struct Probe {
    geometry: LinkGeometry,
    queue: Option<VecDeque<Option<Step>>>,
    quiet: u32,
    seen_xid: u32,
    injected: u64,
}

fn step(idx: u32, window: u32, off: u32, n: u32, last: bool, xid: u32, bad_check: bool) -> Step {
    Step {
        chunk: Chunk {
            idx,
            window,
            off,
            n,
            last,
            end: false,
            xid,
            check_ok: !bad_check,
        },
        payload: vec![0; n as usize],
        bad_check,
    }
}

/// The cases for an image whose windows 1 and 2 hold `geometry.window_rows`. `None` is an idle frame. A chunk of no words is
/// never used: the DSP's check reads the check word from a register that only a chunk with a payload sets, so it counts every
/// empty chunk as bad. A taken chunk writes one zero: the spare word 23 of the last row of a registry window (a row's default),
/// the stats period word of window 3 (no overrun counted).
fn cases(geometry: LinkGeometry, first_xid: u32) -> VecDeque<Option<Step>> {
    let tail_payload = geometry.tail.words as u32 - CHUNK_OVERHEAD_WORDS as u32;
    let area = geometry.area_bytes / 4;
    let [r1, r2] = geometry.window_rows.map(|r| r * ROW_WORDS);
    let mut transfers: Vec<Vec<Step>> = vec![];
    let mut x = first_xid;
    let mut next = || {
        x = x % 31 + 1;
        x
    };
    let mut one = |window: u32, off: u32| vec![step(0, window, off, 1, true, next(), false)];
    for (window, end) in [(1, r1), (2, r2)] {
        // the last word of the window is taken, the word past it is refused (with no registry: every word is)
        if end > 0 {
            transfers.push(one(window, end - 1));
        }
        transfers.push(one(window, end));
    }
    transfers.push(one(3, 2));
    transfers.push(one(3, 3));
    // window 0: past the area; a chunk that starts in the slot block must end in it
    transfers.push(one(0, area));
    let xid = next();
    transfers.push(vec![step(0, 0, SLOT_WORDS - 1, 2, true, xid, false)]);
    // a payload longer than the tail holds
    let xid = next();
    transfers.push(vec![step(
        0,
        0,
        SLOT_WORDS,
        tail_payload + 1,
        true,
        xid,
        false,
    )]);
    // a bad check word is counted and the chunk dropped; its resend is taken
    let xid = next();
    transfers.push(vec![
        step(0, 3, 2, 1, false, xid, true),
        step(0, 3, 2, 1, true, xid, false),
    ]);
    // a refused transfer stays stopped: a well formed chunk after it is not taken
    let xid = next();
    transfers.push(vec![
        step(0, 1, r1, 1, false, xid, false),
        step(0, 3, 2, 1, true, xid, false),
    ]);
    let mut queue = VecDeque::new();
    for transfer in transfers {
        let xid = transfer[0].chunk.xid;
        for s in transfer {
            queue.push_back(Some(s));
            queue.extend((0..SETTLE_FRAMES).map(|_| None));
        }
        let mut end = step(0, 0, 0, 0, false, xid, false);
        end.chunk.end = true;
        queue.push_back(Some(end));
        queue.extend((0..SETTLE_FRAMES).map(|_| None));
    }
    queue
}

impl Probe {
    pub fn new(geometry: LinkGeometry) -> Self {
        Self {
            geometry,
            queue: None,
            quiet: 0,
            seen_xid: 0,
            injected: 0,
        }
    }

    /// The frame to give both peers: `tx` itself, or `tx` with the next case in its tail.
    pub fn frame(&mut self, tx: &[u8]) -> Vec<u8> {
        let tail = self.geometry.tail;
        if let Some(c) = Chunk::parse(tx, tail) {
            self.quiet = 0;
            self.seen_xid = c.xid;
            return tx.to_vec();
        }
        self.quiet += 1;
        if self.quiet < QUIET_FRAMES {
            return tx.to_vec();
        }
        // the xids follow the runtime's last one, so a case never joins a transfer of the session
        let (geometry, seen) = (self.geometry, self.seen_xid);
        let queue = self.queue.get_or_insert_with(|| cases(geometry, seen));
        let Some(Some(s)) = queue.pop_front() else {
            return tx.to_vec();
        };
        let mut out = tx.to_vec();
        // a payload longer than the tail holds is announced by `n` only
        let held = tail.words - CHUNK_OVERHEAD_WORDS;
        let words = s
            .chunk
            .encode(&s.payload[..s.payload.len().min(held)], s.bad_check);
        for (i, w) in words.iter().enumerate() {
            put_word(&mut out, tail.off + 4 * i, *w);
        }
        self.injected += 1;
        out
    }

    /// Chunks injected so far.
    pub fn injected(&self) -> u64 {
        self.injected
    }
}
