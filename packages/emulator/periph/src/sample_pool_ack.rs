//! The sample pool's 16-byte reply extension, answered like the DSP that has the pool (`dsp: 'link'`).
//!
//! `core/sample-pool` lengthens the DSPI2 wire by 16 bytes (`cf.link.hook.boot_wire_size` on the ColdFire, the size literal at
//! `dsp.link.site.boot_wire_size` on the DSP) and sends its pages to the DSP's link port 0: a tag word and 1,024 payload words, in
//! the byte order of the stock word helper (least significant byte first). The DSP checks each tag, copies the page into DDR and
//! publishes what it did in the extension of every reply record. Only the extension is observable to the ColdFire, so this models
//! the receiver's counters and nothing of the copy. The rules are `spw_dsp_rule` of `runtime/platform/sample-pool/src/cf/pool_wire.h`
//! and the receive callback and `_sp_reply` of `src/dsp/dn2/sample-pool.s`, which this follows line by line.
//!
//! Not modelled: the dead status (3) the DSP enters when its driver is in a state the callback does not expect; the host never makes
//! one, and a healthy DSP never reports it.

use crate::dsp_frame::put_word;
use crate::dspi::FRAME_BYTES;
use crate::snap::{Reader, Writer};

/// Bytes the extension adds to the stock reply record.
pub const EXTENSION_BYTES: usize = 16;
/// The site of the wire-size retarget this module answers (the end of the plan's site name).
const SITE: &str = ".site.boot_wire_size";
/// One page frame on the link port: the tag word and 1,024 payload words.
const FRAME: usize = 4 + 4096;

const MAGIC: u32 = 0x5350;
const VERSION: u32 = 2;
const XOR: u32 = 0x5a5a;
const TAG_PREFIX: u32 = 0xd;
const ERR_TAG: u32 = 4;
const ERR_SEQ: u32 = 5;
const ST_ARMED: u32 = 1;
const ST_ERROR: u32 = 2;

/// How many bytes past the stock record a plan's widening adds, when this module answers it: the site is the boot-only size getter
/// and the wire it sets is the stock record plus the extension. `None` for any other widening, or one whose size is unknown.
pub fn answered_extra(site: &str, wire_bytes: Option<u32>) -> Option<usize> {
    (site.ends_with(SITE) && wire_bytes == Some((FRAME_BYTES + EXTENSION_BYTES) as u32))
        .then_some(EXTENSION_BYTES)
}

/// The bytes past the stock record that answering every widening `(site, wire bytes)` of a plan adds; `Err(site)` names the first
/// widening this module does not answer.
pub fn plan_extra<'a>(
    widenings: impl IntoIterator<Item = (&'a str, Option<u32>)>,
) -> Result<usize, &'a str> {
    let mut extra = 0;
    for (site, wire_bytes) in widenings {
        extra += answered_extra(site, wire_bytes).ok_or(site)?;
    }
    Ok(extra)
}

/// The receiver's counters: what `_sp_status`, `_sp_error`, `_sp_errcount`, `_sp_pages` and `_sp_last` hold.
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

    /// The extension the DSP publishes in its next record: eight halves as four words (`_sp_reply`).
    pub fn extension(&self) -> [u32; 4] {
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

    /// The reply record `reply` (the stock 2,748 bytes) lengthened by the extension.
    pub fn append_to(&self, reply: &mut Vec<u8>) {
        debug_assert_eq!(reply.len(), FRAME_BYTES);
        reply.resize(FRAME_BYTES + EXTENSION_BYTES, 0);
        for (i, word) in self.extension().into_iter().enumerate() {
            put_word(reply, FRAME_BYTES + 4 * i, word);
        }
    }

    pub fn save(&self, w: &mut Writer) {
        for v in [
            self.status,
            self.error,
            self.errcount,
            self.count,
            self.last,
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
        ] {
            *v = r.u32()?;
        }
        self.partial = r.bytes()?.to_vec();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
