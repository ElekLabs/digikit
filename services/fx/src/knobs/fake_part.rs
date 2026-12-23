//! Fakes of the kits' words and of the project's window, for the tests of the rules over the part.
use super::identity::Identity;
use super::kit_words::{KitWords, ALL_KITS};
use super::part_window::{Full, PartWindow, Window};
use crate::image::WORDS;
use dkrt_abi::dsp::MAX_FX;
use std::vec::Vec;

/// A window over a `Vec` that takes at most `cap` bytes.
pub(crate) struct VecWindow {
    pub(crate) bytes: Vec<u8>,
    pub(crate) cap: usize,
    /// Calls to `replace` so far, and the growing call (counted from 0) that is refused although it fits (none: only the capacity refuses).
    pub(crate) calls: usize,
    pub(crate) refuse_at: Option<usize>,
}

impl VecWindow {
    pub(crate) fn new(bytes: &[u8], cap: usize) -> Self {
        VecWindow {
            bytes: bytes.to_vec(),
            cap,
            calls: 0,
            refuse_at: None,
        }
    }
}

impl PartWindow for VecWindow {
    fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    fn replace(&mut self, at: usize, remove: usize, insert: usize) -> Result<Window<'_>, Full> {
        let call = self.calls;
        self.calls += 1;
        // a replacement that does not grow the part is never refused (the contract of the window)
        if (self.refuse_at == Some(call) && insert > remove)
            || self.bytes.len() - remove + insert > self.cap
        {
            return Err(Full);
        }
        self.bytes.splice(at..at + remove, std::vec![0; insert]);
        let (head, behind) = self.bytes.split_at_mut(at + insert);
        Ok(Window {
            new: &mut head[at..],
            behind,
        })
    }
}

/// The words of every kit (the project's and the scratch kit), all zero.
pub(crate) struct Kits(pub(crate) Vec<[[u16; WORDS]; MAX_FX]>);

impl Kits {
    pub(crate) fn new() -> Self {
        Kits(std::vec![[[0; WORDS]; MAX_FX]; ALL_KITS])
    }
    pub(crate) fn row(&self, kit: usize, row: usize) -> [u16; WORDS] {
        self.0[kit][row]
    }
    pub(crate) fn turn(&mut self, kit: usize, row: usize, word: usize, v: u16) {
        self.0[kit][row][word] = v;
    }
    /// The stock copies a kit whole (pattern copy, kit copy, paste).
    pub(crate) fn copy(&mut self, from: usize, to: usize) {
        self.0[to] = self.0[from];
    }
}

impl KitWords for Kits {
    fn get(&self, kit: usize, row: usize, word: usize) -> u16 {
        self.0[kit][row][word]
    }
    fn set(&mut self, kit: usize, row: usize, word: usize, value: u16) {
        self.0[kit][row][word] = value;
    }
}

pub(crate) const GAIN: Identity = Identity {
    key: 0x1111_aaaa,
    nknob: 7,
    defaults: [0x3200, 0, 0, 0, 0, 0, 0, 0x7f00],
};
pub(crate) const WIDE: Identity = Identity {
    key: 0x2222_bbbb,
    nknob: 7,
    defaults: [0x1900, 0, 0, 0, 0, 0, 0, 0x4000],
};
