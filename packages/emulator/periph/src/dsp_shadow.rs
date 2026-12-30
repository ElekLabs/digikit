//! The words the ColdFire has written into the DSP's memory over the code channel, as the link responder sees them.
//!
//! The responder runs no DSP, but it decides exactly which chunks the DSP would store ([`crate::link_receiver::Receiver`]), so
//! it can keep what the DSP's memory would hold at those addresses: the value the ColdFire sent. A read answers `None` for every
//! byte not known that way: a word never written, and a word the DSP itself writes (its answer would differ from the value sent).
//! The shadow never answers zero for either, so a reader that needs the DSP fails instead of reading a made-up value.
//!
//! The DSP-written words are the ones the owner of a window's rows documents as the DSP's: the adapter words of an effect row
//! (`runtime/platform/fx/module.toml`; the DSP rewrites words 14, 17 and 23 while it runs, `dkrt_abi::dsp`), and the
//! first word of the state an effect row points to (its call counter, which the DSP counts up). The equivalence script `tools/devtools/link_memory_equiv.ts`
//! compares the shadow with a real DSP and names any other word the DSP changes.

use crate::snap::{Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};

/// Words of one row of a registry window (windows 1 and 2).
pub const ROW_WORDS: u32 = 24;
/// Words of the slot block at the start of window 0.
const SLOT_WORDS: u32 = 16;
/// Window 2 (effect rows) words the DSP writes: `dis`, the fault count and `was`.
const FX_DSP_WORDS: [u32; 3] = [14, 17, 23];
/// The word of an effect row that points to the effect's state, whose first word the DSP counts.
const FX_STATE_WORD: u32 = 2;

/// Where the windows sit in the DSP's memory: byte addresses, as the image's symbols give them (`_dl_slots`, `_dl_area`,
/// `window1.rows`, `window2.rows`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowBases {
    pub slots: u32,
    pub area: u32,
    pub rows: [u32; 2],
}

#[derive(Clone, Debug, Default)]
pub struct DspShadow {
    bases: WindowBases,
    /// The words written, by byte address.
    words: BTreeMap<u32, u32>,
    /// Addresses of words the DSP writes: never claimed, whenever the ColdFire writes them.
    dsp_written: BTreeSet<u32>,
}

impl DspShadow {
    pub fn new(bases: WindowBases) -> Self {
        Self {
            bases,
            ..Self::default()
        }
    }

    /// The byte address of word `off` of `window`; `None` for the stats window, which holds no memory the image's
    /// symbols name.
    fn address(&self, window: u32, off: u32) -> Option<u32> {
        let b = &self.bases;
        match window {
            0 if off < SLOT_WORDS => Some(b.slots.wrapping_add(4 * off)),
            // word 16 of the window is the first word of the area: the area starts SLOT_WORDS words before `area`
            0 => Some(b.area.wrapping_add(4 * (off - SLOT_WORDS))),
            w @ (1 | 2) => Some(b.rows[w as usize - 1].wrapping_add(4 * off)),
            _ => None,
        }
    }

    /// Whether the DSP writes word `off` of `window`.
    fn dsp_writes(window: u32, off: u32) -> bool {
        window == 2 && FX_DSP_WORDS.contains(&(off % ROW_WORDS))
    }

    /// The DSP stored the payload of an accepted chunk at word `off` of `window`.
    pub fn write(&mut self, window: u32, off: u32, payload: &[u32]) {
        for (i, &value) in payload.iter().enumerate() {
            let off = off + i as u32;
            let Some(addr) = self.address(window, off) else {
                continue;
            };
            if Self::dsp_writes(window, off) {
                self.dsp_written.insert(addr);
                self.words.remove(&addr);
                continue;
            }
            if window == 2 && off % ROW_WORDS == FX_STATE_WORD {
                // the first word of the state the row names is the effect's call counter
                self.dsp_written.insert(value);
                self.words.remove(&value);
            }
            if !self.dsp_written.contains(&addr) {
                self.words.insert(addr, value);
            }
        }
    }

    /// `len` bytes at `addr`, `None` where the byte is not known (little endian, as a DSP word reads in memory).
    pub fn read(&self, addr: u32, len: usize) -> Vec<Option<u8>> {
        (0..len as u32)
            .map(|i| {
                let a = addr.wrapping_add(i);
                self.words
                    .get(&(a & !3))
                    .map(|w| w.to_le_bytes()[(a & 3) as usize])
            })
            .collect()
    }

    /// The word at `addr` (a multiple of 4 or not), when all four of its bytes are known.
    pub fn word(&self, addr: u32) -> Option<u32> {
        let bytes: Option<Vec<u8>> = self.read(addr, 4).into_iter().collect();
        bytes.map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn save(&self, w: &mut Writer) {
        w.u32(self.words.len() as u32);
        for (&addr, &value) in &self.words {
            w.u32(addr);
            w.u32(value);
        }
        w.u32(self.dsp_written.len() as u32);
        for &addr in &self.dsp_written {
            w.u32(addr);
        }
    }

    pub fn load(&mut self, r: &mut Reader) -> Result<(), String> {
        self.words.clear();
        self.dsp_written.clear();
        for _ in 0..r.u32()? {
            let (addr, value) = (r.u32()?, r.u32()?);
            self.words.insert(addr, value);
        }
        for _ in 0..r.u32()? {
            self.dsp_written.insert(r.u32()?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
