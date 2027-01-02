//! The words of the page transport (docs/design/dn2-sample-pool.md section 2). The DSP side is `dks/dsp/page-receiver-dn2.s`.
//!
//! One frame on link port 0 is a 32-bit tag and 4,096 bytes. A page tag is `0xD0000000 | seq8 << 20 | page_index20`: the index counts 4 KiB
//! pages from the start of the memory; `seq8` grows by one per accepted page, and an exact repeat of the last tag is accepted again.
//! A tag with the prefix `0xC` asks for the acknowledgement and carries no page.
//!
//! The DSP answers in the `memory_ack` words of its reply record ([dsp.reply] of sdk/decl), eight halves as four words (the low half first), only
//! for a while after a frame of the sender:
//! `h0` 0x5350, `h1` 3 (version), `h2` status (0 unarmed, 1 armed and idle, 2 armed after an error, 3 dead), `h3` error code | error count
//! << 8, `h4 h5` pages accepted since boot, `h6` the last accepted tag (seq8 << 8 | page & 0xff), `h7` the sum of the others xor 0x5a5a.

pub const TAG_PAGE: u32 = 0xd000_0000;
pub const TAG_ASK: u32 = 0xc000_0000;
pub const ACK_MAGIC: u16 = 0x5350;
pub const ACK_VERSION: u16 = 3;
pub const ACK_XOR: u16 = 0x5a5a;
pub const STATUS_ARMED: u32 = 1;
pub const STATUS_ERROR: u32 = 2;
pub const STATUS_DEAD: u32 = 3;
/// A bad tag prefix or page index: nothing was written.
pub const ERR_TAG: u32 = 4;
/// A sequence number that is neither the next one nor the last one.
pub const ERR_SEQ: u32 = 5;

pub fn page_tag(seq: u32, page: u32) -> u32 {
    TAG_PAGE | ((seq & 0xff) << 20) | (page & 0xf_ffff)
}

/// The `h6` that acknowledges `tag`.
pub fn tag_last(tag: u32) -> u32 {
    (((tag >> 20) & 0xff) << 8) | (tag & 0xff)
}

/// One decoded acknowledgement.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Ack {
    pub status: u32,
    pub error: u32,
    pub errcount: u32,
    pub count: u32,
    pub last: u32,
}

impl Ack {
    /// `None` for a wrong magic, version or checksum, or a status above 3: a record without our words, or one the interrupt rewrote
    /// under the reader.
    pub fn decode(words: [u32; 4]) -> Option<Ack> {
        let mut h = [0u16; 8];
        for (i, word) in words.into_iter().enumerate() {
            h[2 * i] = word as u16;
            h[2 * i + 1] = (word >> 16) as u16;
        }
        let sum = h[..7].iter().fold(0u16, |s, &x| s.wrapping_add(x));
        if h[0] != ACK_MAGIC
            || h[1] != ACK_VERSION
            || u32::from(h[2]) > STATUS_DEAD
            || h[7] != sum ^ ACK_XOR
        {
            return None;
        }
        Some(Ack {
            status: h[2].into(),
            error: (h[3] & 0xff).into(),
            errcount: (h[3] >> 8).into(),
            count: u32::from(h[4]) | (u32::from(h[5]) << 16),
            last: h[6].into(),
        })
    }
}

#[cfg(test)]
mod tests;
