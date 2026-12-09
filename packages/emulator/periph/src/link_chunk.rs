//! A chunk of the DSP code channel as the DSP reads it from the tail of the frame (finding 31 "Chunk format",
//! `dsp-link.inc`): two header words, `n` payload words and a check word.

use crate::dsp_frame::word_at;

pub const CHUNK_MAGIC: u32 = 0xD15C;
/// Header and check: the payload of a chunk is at most the tail's words less these.
pub const CHUNK_OVERHEAD_WORDS: usize = 3;

/// Where the chunk tail sits in the frame (`[digikit] dsp_tail_off`, `dsp_tail_words` of the device file).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tail {
    pub off: usize,
    pub words: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub idx: u32,
    pub window: u32,
    pub off: u32,
    pub n: u32,
    pub last: bool,
    pub end: bool,
    pub xid: u32,
    /// The check word matches the words before it.
    pub check_ok: bool,
}

impl Chunk {
    /// The words of the chunk as the ColdFire writes them at the start of the tail: header, `payload` (`n` words) and the check
    /// word (`bad_check` flips it). The inverse of [`Chunk::parse`].
    pub fn encode(&self, payload: &[u32], bad_check: bool) -> Vec<u32> {
        let w0 = CHUNK_MAGIC | self.idx << 16 | self.window << 30;
        let w1 = self.off
            | self.n << 17
            | (self.last as u32) << 25
            | (self.end as u32) << 26
            | self.xid << 27;
        let mut words = vec![w0, w1];
        words.extend_from_slice(payload);
        let (mut s1, mut s2) = (0u32, 0u32);
        for w in &words {
            s1 = s1.wrapping_add(*w);
            s2 = s2.wrapping_add(s1);
        }
        words.push(s1 ^ s2 ^ bad_check as u32);
        words
    }

    /// The `n` payload words of this chunk, which `parse` took from `tx`. Call it only for a chunk whose `n` fits the tail.
    pub fn payload(&self, tx: &[u8], tail: Tail) -> Vec<u32> {
        (0..self.n as usize)
            .map(|i| word_at(tx, tail.off + 4 * (2 + i)))
            .collect()
    }

    /// The chunk at the start of the tail of `tx`, if the magic is there. The DSP reads only the header words first and
    /// the check last, so a bad `n` is reported with `check_ok` false rather than read past the tail.
    pub fn parse(tx: &[u8], tail: Tail) -> Option<Chunk> {
        if tail.words < CHUNK_OVERHEAD_WORDS || tx.len() < tail.off + 4 * tail.words {
            return None;
        }
        let word = |i: usize| word_at(tx, tail.off + 4 * i);
        let (w0, w1) = (word(0), word(1));
        if w0 & 0xffff != CHUNK_MAGIC {
            return None;
        }
        let n = (w1 >> 17) & 0xff;
        let check_ok = n as usize <= tail.words - CHUNK_OVERHEAD_WORDS && {
            let (mut s1, mut s2) = (0u32, 0u32);
            for i in 0..2 + n as usize {
                s1 = s1.wrapping_add(word(i));
                s2 = s2.wrapping_add(s1);
            }
            s1 ^ s2 == word(2 + n as usize)
        };
        Some(Chunk {
            idx: (w0 >> 16) & 0x3fff,
            window: w0 >> 30,
            off: w1 & 0x1ffff,
            n,
            last: w1 >> 25 & 1 != 0,
            end: w1 >> 26 & 1 != 0,
            xid: w1 >> 27,
            check_ok,
        })
    }
}
