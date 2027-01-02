//! The 2,748-byte DSPI2 frame between the ColdFire and the DSP, in the words of the DSP side: the one place of
//! this crate that knows where a field sits. `tools/sharc_dev/dspiframe.py` holds the transport facts and
//! `docs/findings/31-dsp-link.md` the record; the DSP side of every field is `runtime/platform/dsp-link/src/dsp/dsp-link.inc`.
//!
//! A DSP word crosses the wire as two big-endian halfwords, the low half first (finding 31, "Byte order of the wire
//! units"). The ColdFire's frame is the *tx* frame (the link tail carries chunks, [`tx_word`]); the DSP's reply is the
//! *rx* frame, which is the DSP's reply record: word 0 the block's cycle delta, our status byte (the block count), and in our
//! bytes of its rows (`dkrt_sdk::reply`) the acknowledgement of the transfer in progress and the fault table of a reply that
//! was asked for it ([`Record`]).

use crate::dspi::FRAME_BYTES;
use dkrt_sdk::reply;

/// Offset of record word 0, the stock block cycle delta (rotated by 16 bits). Read by `core/health` only (finding 125).
pub const CYCLE_OFF: usize = 0;
/// Low half of the first acknowledgement word: `ACK_MAGIC | cum << 16`; the second is `xid | status << 8 | nerr << 16`.
pub const ACK_MAGIC: u32 = 0xA5D1;

/// Words of the diagnostic block (`dl_diag`) and the ones the ColdFire acts on.
pub const DIAG_WORDS: usize = reply::DIAG_WORDS;
/// Word 0: low half `DIAG_MAGIC`, high half the word count.
pub const DIAG_MAGIC: u32 = 0xD1A6;
/// Word 1: blocks that ran the link hook. The runtime's stall watch needs it to grow while the DSP runs.
pub const DIAG_HEARTBEAT: usize = 1;

/// Whether the record byte at `off` is one of the acknowledgement's.
pub fn ack_byte(off: usize) -> bool {
    (0..reply::ACK_WORDS).any(|w| (0..4).any(|i| reply::byte_of(reply::ACK + w, i) == off))
}

/// A DSP word as it sits on the wire at `off`: low half first, each half big-endian.
pub fn put_word(frame: &mut [u8], off: usize, word: u32) {
    frame[off..off + 2].copy_from_slice(&(word as u16).to_be_bytes());
    frame[off + 2..off + 4].copy_from_slice(&((word >> 16) as u16).to_be_bytes());
}

/// The DSP word at `off` of a frame (the inverse of [`put_word`]).
pub fn word_at(frame: &[u8], off: usize) -> u32 {
    let low = u16::from_be_bytes([frame[off], frame[off + 1]]) as u32;
    let high = u16::from_be_bytes([frame[off + 2], frame[off + 3]]) as u32;
    high << 16 | low
}

/// The DSP's reply record under construction. Every byte not set is zero, as the DSP leaves it.
pub struct Record(Vec<u8>);

impl Record {
    pub fn new() -> Self {
        Self(vec![0; FRAME_BYTES])
    }
    pub fn set_cycle_delta(&mut self, delta: u32) {
        // the engine stores the delta rotated by 16 bits
        put_word(&mut self.0, CYCLE_OFF, delta.rotate_left(16));
    }
    /// What every block carries: the status byte of the block count (no fault), and nobody running.
    pub fn set_block(&mut self, beat: u32) {
        // the record's bytes are the ColdFire's: the high byte of the status halfword comes first
        self.0[reply::WHO_BYTE] = 0;
        self.0[reply::BEAT_BYTE] = reply::beat_byte(beat, 0);
    }
    /// A word of the fault table, in the rows: only in a reply that was asked for it.
    pub fn set_diag(&mut self, j: usize, word: u32) {
        reply::put(&mut self.0, reply::DIAG + j, word);
    }
    /// The acknowledgement the DSP writes while a transfer is active.
    pub fn set_ack(&mut self, cum: u32, xid: u32, status: u32, nerr: u32) {
        reply::put(&mut self.0, reply::ACK, ACK_MAGIC | cum << 16);
        reply::put(&mut self.0, reply::ACK + 1, xid | status << 8 | nerr << 16);
    }
    /// The sample pool's acknowledgement, in the `memory_ack` words of the rows: only while its sender asks.
    pub fn set_memory_ack(&mut self, words: [u32; reply::MEMORY_ACK_WORDS]) {
        for (j, word) in words.into_iter().enumerate() {
            reply::put(&mut self.0, reply::MEMORY_ACK + j, word);
        }
    }
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

impl Default for Record {
    fn default() -> Self {
        Self::new()
    }
}
