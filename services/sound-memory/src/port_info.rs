//! `PortInfo`: what the flashed part of an image says of the road into the DSP's memory, its table `memory_port_info`
//! (runtime/platform/dsp-memory-port). The flashed part stays on a unit for a long time and the card changes, so the table states its own
//! size and a version. It grows by new words at its end. The card reads the words that it knows and refuses only what it cannot work with.
//!
//! Words: magic `DKMP`, the bytes of the table, the version, the bytes of the DSP's port block (sdk/dsp/contract/dk_memory_port.inc), the
//! bytes that one receive buffer holds, the receive buffers, then the physical base and the bytes of the DDR range. The version changes
//! only when a word changes its meaning.
use dkrt_sdk::{E_DSP_IMPORT, E_SVC_ABI};

/// The name of the table in the image's info table.
pub const PORT_INFO_NAME: &[u8] = b"memory_port_info";

const MAGIC: u32 = 0x444b_4d50;
/// The version that this card reads.
const VERSION: u32 = 1;
const TABLE_BYTES: u32 = 32;
/// The port block up to `DK_MEMORY_PAGE_COUNT`, the last word that the page receiver reads.
const BLOCK_BYTES: u32 = 72;
/// A frame of the sender: the tag and one page.
const FRAME_BYTES: u32 = 4 + crate::source::PAGE_BYTES as u32;

/// The memory behind a road that this card can use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PortInfo {
    /// The physical base of the DDR range.
    pub base: u32,
    pub bytes: u32,
}

impl PortInfo {
    /// Read the table word by word. The error is the status that the service refuses to start with, and its text says what to do:
    /// `E_DSP_IMPORT` for a flashed part that is too old ("flash digikit"), `E_SVC_ABI` for one that is newer than this card in a way it
    /// cannot read ("update the system package").
    pub fn read(word: impl Fn(usize) -> u32) -> Result<Self, i32> {
        if word(0) != MAGIC {
            return Err(E_SVC_ABI);
        }
        // the size first: a shorter table has no later words
        if word(1) < TABLE_BYTES || word(2) < VERSION {
            return Err(E_DSP_IMPORT);
        }
        if word(2) > VERSION {
            return Err(E_SVC_ABI);
        }
        if word(3) < BLOCK_BYTES || word(4) < FRAME_BYTES || word(5) == 0 {
            return Err(E_DSP_IMPORT);
        }
        Ok(PortInfo {
            base: word(6),
            bytes: word(7),
        })
    }
}

#[cfg(test)]
mod tests;
