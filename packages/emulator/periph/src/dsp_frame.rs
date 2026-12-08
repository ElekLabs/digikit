//! The 2,748-byte DSPI2 frame between the ColdFire and the DSP, in the words of the DSP side: the one place of
//! this crate that knows where a field sits. `tools/sharc_dev/dspiframe.py` holds the transport facts and
//! `docs/findings/31-dsp-link.md` the record; the DSP side of every field is `runtime/platform/dsp-link/src/dsp/dsp-link.inc`.
//!
//! A DSP word crosses the wire as two big-endian halfwords, the low half first (finding 31, "Byte order of the wire
//! units"). The ColdFire's frame is the *tx* frame (the link tail carries chunks, [`tx_word`]); the DSP's reply is the
//! *rx* frame, which is the DSP's reply record: word 0 the block's cycle delta, 32 diagnostic words, and the
//! acknowledgement of the transfer in progress ([`Record`]).

use crate::dspi::FRAME_BYTES;

/// Offset of record word 0, the stock block cycle delta (rotated by 16 bits). Read by `core/health` only (finding 125).
pub const CYCLE_OFF: usize = 0;
/// The acknowledgement slot: three halfword pairs, `ACK_MAGIC | cum << 16`, `xid | status << 8 | nerr << 16`.
pub const ACK_OFF: usize = 0x60;
pub const ACK_MAGIC: u32 = 0xA5D1;

/// Words of the diagnostic block (`dl_diag`) and the ones the ColdFire acts on.
pub const DIAG_WORDS: usize = 32;
/// Word 0: low half `DIAG_MAGIC`, high half the word count.
pub const DIAG_MAGIC: u32 = 0xD1A6;
/// Word 1: blocks that ran the link hook. The runtime's stall watch needs it to grow while the DSP runs.
pub const DIAG_HEARTBEAT: usize = 1;

/// Record offset of diagnostic word `j`: two words in each of the slot rows 1 to 16 (a row is 0x54 bytes from 0x1c; the
/// words sit at +0x44 and +0x48).
pub const fn diag_off(j: usize) -> usize {
    4 * (7 + 21 * (1 + j / 2) + 17 + (j & 1))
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
    pub fn set_diag(&mut self, j: usize, word: u32) {
        put_word(&mut self.0, diag_off(j), word);
    }
    /// The acknowledgement the DSP writes while a transfer is active.
    pub fn set_ack(&mut self, cum: u32, xid: u32, status: u32, nerr: u32) {
        put_word(&mut self.0, ACK_OFF, ACK_MAGIC | cum << 16);
        put_word(&mut self.0, ACK_OFF + 4, xid | status << 8 | nerr << 16);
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
