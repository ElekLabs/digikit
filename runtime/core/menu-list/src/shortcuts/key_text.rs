//! The text of a binding's keys, for the page: `FUNC+LEFT`, `TRK+TRIG1-16`. A pure function over the key pair; no allocation.

use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;

/// The names of the logical keys, indexed by key number (`sdk/decl/keys.toml`; 0 is no key).
const NAMES: [&str; 50] = [
    "",
    "PAGE_TRIG",
    "SRC",
    "FLTR",
    "AMP",
    "FX",
    "MOD",
    "PRESET",
    "SETTINGS",
    "TEMPO",
    "YES",
    "UP",
    "NO",
    "LEFT",
    "DOWN",
    "RIGHT",
    "TRK",
    "FUNC",
    "KEYBOARD",
    "RECORD",
    "PLAY",
    "STOP",
    "PAGE",
    "PTN",
    "SONG",
    "TRIG1",
    "TRIG2",
    "TRIG3",
    "TRIG4",
    "TRIG5",
    "TRIG6",
    "TRIG7",
    "TRIG8",
    "TRIG9",
    "TRIG10",
    "TRIG11",
    "TRIG12",
    "TRIG13",
    "TRIG14",
    "TRIG15",
    "TRIG16",
    "ENC1",
    "ENC2",
    "ENC3",
    "ENC4",
    "ENC5",
    "ENC6",
    "ENC7",
    "ENC8",
    "LEVEL_PUSH",
];

/// The text of a key pair in a buffer of its own; longer text is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyText {
    buf: [u8; KeyText::BYTES],
    len: usize,
}

impl KeyText {
    /// The buffer's size: the longest pair is `PAGE_TRIG+LEVEL_PUSH` and a group of the same length.
    pub const BYTES: usize = 24;

    /// The text of `keys`: the hold key, `+`, the press key or the range (`TRIG1-16`). No hold key shows the press alone.
    pub fn of(keys: &KeyPair) -> KeyText {
        let mut t = KeyText {
            buf: [0; Self::BYTES],
            len: 0,
        };
        if keys.hold() != 0 {
            t.push(name(u32::from(keys.hold())));
            t.push("+");
        }
        t.push_range(&keys.press());
        t
    }

    pub fn as_str(&self) -> &str {
        // only whole `&str` pieces are pushed, cut at a char boundary of ASCII text
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    fn push(&mut self, text: &str) {
        for b in text.bytes() {
            if self.len < Self::BYTES {
                self.buf[self.len] = b;
                self.len += 1;
            }
        }
    }

    fn push_range(&mut self, range: &KeyRange) {
        let first = name(u32::from(range.first()));
        if range.count() <= 1 {
            self.push(first);
            return;
        }
        let last = name(u32::from(range.first()) + u32::from(range.count()) - 1);
        let stem = first.trim_end_matches(|c: char| c.is_ascii_digit());
        // consecutive numbered keys read as `TRIG1-16`; others as `A-B`
        match last.strip_prefix(stem) {
            Some(number) if stem.len() < first.len() && !number.is_empty() => {
                self.push(first);
                self.push("-");
                self.push(number);
            }
            _ => {
                self.push(first);
                self.push("-");
                self.push(last);
            }
        }
    }
}

fn name(key: u32) -> &'static str {
    NAMES.get(key as usize).copied().unwrap_or("?")
}

#[cfg(test)]
mod tests;
