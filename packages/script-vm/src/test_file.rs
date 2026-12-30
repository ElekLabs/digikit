//! A bytecode file built from instruction words, for the unit tests of the verifier and the interpreter: they need files that the
//! compiler would not write.
extern crate std;

use std::vec::Vec;

use crate::isa::{MAGIC, VERSION};

pub(crate) fn word(op: u8, a: u8, b: u8, c: u8) -> u32 {
    u32::from_be_bytes([op, a, b, c])
}

pub(crate) fn signed(op: u8, a: u8, offset: i16) -> u32 {
    let [b, c] = offset.to_be_bytes();
    word(op, a, b, c)
}

/// A file of the functions `(parameter count, register count, code)` with no params and no constants; the entry is the first.
pub(crate) fn file(functions: &[(u8, u8, &[u32])]) -> Vec<u8> {
    let code: Vec<u32> = functions.iter().flat_map(|f| f.2.iter().copied()).collect();
    let mut out = Vec::from(MAGIC);
    out.extend([VERSION, 0]);
    for count in [0, 0, functions.len(), code.len(), 0, 0] {
        out.extend((count as u16).to_be_bytes());
    }
    let mut offset = 0u16;
    for (params, registers, words) in functions {
        out.extend(offset.to_be_bytes());
        out.extend([*params, *registers]);
        offset += words.len() as u16;
    }
    for w in code {
        out.extend(w.to_be_bytes());
    }
    out
}
