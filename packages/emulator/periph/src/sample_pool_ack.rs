//! The sample pool's receiver, modelled like the DSP that has the pool (`dsp: 'link'`).
//!
//! The samples service sends its pages to the DSP's link port 0: a tag word and 1,024 payload words, in the byte order of the stock
//! word helper (least significant byte first). The DSP checks each tag, copies the page into DDR and, while the sender asks, writes
//! what it did into the `memory_ack` words of its reply record ([dsp.reply] of sdk/decl). Only those words are observable to the ColdFire, so
//! this models the receiver's counters and nothing of the copy. The rules are `services/samples/sound-memory/src/link/wire.rs` and the receive
//! callback and block tail of the DSP source (`services/samples/dks/dsp/page-receiver-dn2.s`), which this follows line by line.
//!
//! Not modelled: the dead status (3) the DSP enters when its driver is in a state the callback does not expect; the host never makes
//! one, and a healthy DSP never reports it.

use crate::snap::{Reader, Writer};

/// One page frame on the link port: the tag word and 1,024 payload words.
const FRAME: usize = 4 + 4096;

const MAGIC: u32 = 0x5350;
const VERSION: u32 = 3;
const XOR: u32 = 0x5a5a;
const TAG_PREFIX: u32 = 0xd;
/// A frame with this prefix only asks for the acknowledgement.
const ASK_PREFIX: u32 = 0xc;
/// Blocks the acknowledgement stays up after the last frame (`PR_REPORT_BLOCKS` of the DSP source).
const REPORT_BLOCKS: u32 = 750;
const ERR_TAG: u32 = 4;
const ERR_SEQ: u32 = 5;
const ST_ARMED: u32 = 1;
const ST_ERROR: u32 = 2;

/// The receiver's counters: what `_memory_status`, `_memory_error`, `_memory_error_count`, `_memory_received` and `_memory_last_tag` hold.
pub struct PoolAck {
    /// Pages in the pool's DDR range (`ddr_bytes / 4096`), the bound of a tag's page index.
    pages: u32,
    /// Link bytes of a frame in progress.
    partial: Vec<u8>,
    status: u32,
    error: u32,
    errcount: u32,
    count: u32,
    last: u32,
    /// Blocks left in which the record carries the acknowledgement.
    report: u32,
}

impl PoolAck {
    /// A receiver armed and idle, as the DSP is after its boot: nothing accepted, the last tag the zeroth.
    pub fn new(pages: u32) -> Self {
        Self {
            pages,
            partial: Vec::new(),
            status: ST_ARMED,
            error: 0,
            errcount: 0,
            count: 0,
            last: TAG_PREFIX << 28,
            report: 0,
        }
    }

    /// Link-port bytes, in wire order. Each complete frame is one callback of the DSP.
    pub fn take(&mut self, bytes: &[u8]) {
        self.partial.extend_from_slice(bytes);
        while self.partial.len() >= FRAME {
            let tag = u32::from_le_bytes(self.partial[..4].try_into().unwrap());
            self.partial.drain(..FRAME);
            self.receive(tag);
        }
    }

    fn receive(&mut self, tag: u32) {
        self.report = REPORT_BLOCKS;
        if tag >> 28 == ASK_PREFIX {
            return;
        }
        let page = tag & 0xf_ffff;
        let seq = |t: u32| (t >> 20) & 0xff;
        if tag >> 28 != TAG_PREFIX || page >= self.pages {
            return self.reject(ERR_TAG);
        }
        if tag != self.last {
            if seq(tag) != (seq(self.last) + 1) & 0xff {
                return self.reject(ERR_SEQ);
            }
            self.count += 1;
            self.last = tag;
        }
        self.error = 0;
        self.status = ST_ARMED;
    }

    fn reject(&mut self, code: u32) {
        self.error = code;
        self.errcount += 1;
        self.status = ST_ERROR;
    }

    /// One block of the DSP: the four words it writes into its record while asked, or nothing.
    pub fn block(&mut self) -> Option<[u32; 4]> {
        self.report = self.report.checked_sub(1)?;
        Some(self.words())
    }

    /// The acknowledgement: eight halves as four words.
    fn words(&self) -> [u32; 4] {
        let h3 = (self.errcount & 0xff) << 8 | (self.error & 0xff);
        let h6 = ((self.last >> 20) & 0xff) << 8 | (self.last & 0xff);
        let sum =
            MAGIC + VERSION + self.status + h3 + (self.count & 0xffff) + (self.count >> 16) + h6;
        let h7 = (sum & 0xffff) ^ XOR;
        [
            MAGIC | VERSION << 16,
            self.status | h3 << 16,
            self.count,
            h6 | h7 << 16,
        ]
    }

    pub fn save(&self, w: &mut Writer) {
        for v in [
            self.status,
            self.error,
            self.errcount,
            self.count,
            self.last,
            self.report,
        ] {
            w.u32(v);
        }
        w.bytes(&self.partial);
    }

    pub fn restore(&mut self, r: &mut Reader) -> Result<(), String> {
        for v in [
            &mut self.status,
            &mut self.error,
            &mut self.errcount,
            &mut self.count,
            &mut self.last,
            &mut self.report,
        ] {
            *v = r.u32()?;
        }
        self.partial = r.bytes()?.to_vec();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
