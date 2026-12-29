//! The SHARC+ boot stream (container section 7): a chain of 16-byte block headers (code, target address, byte count,
//! argument; little endian, XOR of the 16 bytes zero) each followed by its payload unless the FILL flag is set.

use crate::error::*;

pub const HEADER_LEN: usize = 16;
const FILL_BIT: u32 = 1 << 8;
const FINAL_BIT: u32 = 1 << 15;

#[derive(Clone, Debug)]
pub struct Block {
    pub offset: usize,
    pub code: u32,
    pub target: u32,
    pub count: u32,
    pub argument: u32,
    pub payload_offset: usize,
}

impl Block {
    pub fn fill(&self) -> bool {
        self.code & FILL_BIT != 0
    }
    pub fn is_final(&self) -> bool {
        self.code & FINAL_BIT != 0
    }
}

fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// Walk the whole blob; every byte must belong to a valid block.
pub fn blocks(blob: &[u8]) -> Result<Vec<Block>> {
    let mut blocks = Vec::new();
    let mut off = 0usize;
    while off + HEADER_LEN <= blob.len() {
        let h = &blob[off..off + HEADER_LEN];
        let x = h.iter().fold(0u8, |a, &b| a ^ b);
        if x != 0 || !matches!(h[3], 0xAB..=0xAD) {
            break;
        }
        let code = u32le(h, 0);
        let b = Block {
            offset: off,
            code,
            target: u32le(h, 4),
            count: u32le(h, 8),
            argument: u32le(h, 12),
            payload_offset: off + HEADER_LEN,
        };
        let plen = if b.fill() { 0 } else { b.count as usize };
        if b.payload_offset + plen > blob.len() {
            break;
        }
        off = b.payload_offset + plen;
        blocks.push(b);
    }
    if off != blob.len() {
        return Err(err!(
            "DSP boot stream: block chain ends at {off:#x} of {:#x} bytes",
            blob.len()
        ));
    }
    Ok(blocks)
}
