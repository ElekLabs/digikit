//! [`Options`]: a list parameter whose stored values are not offered in their order, and not all of them. A value that is not offered plays and is shown; a step goes
//! on from the place of its successor. It is retired: the parameters that depend on the list hold nothing that counts while it does (`KnobTurns::wake`).

/// The options of one list parameter, in units (0 to 7). `offered`: nibble `p` is the value at knob position `p`, plus 1; 0 ends the list. `retired`: nibble `v` is
/// the successor of value `v`, plus 1; 0: `v` is not retired.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub(crate) offered: u32,
    pub(crate) retired: u32,
}

impl Options {
    pub const fn new(offered: u32, retired: u32) -> Options {
        Options { offered, retired }
    }

    /// The successor of the value of the word `raw`, as a word; None when it is not retired.
    pub fn successor(self, raw: i32) -> Option<i32> {
        let next = self.retired >> (4 * (raw >> 8).clamp(0, 7)) & 0xf;
        (next != 0).then(|| (next as i32 - 1) << 8)
    }

    /// The knob position of the word `raw`, as a word: that of its successor when retired.
    pub fn position(self, raw: i32) -> i32 {
        let value = (self.successor(raw).unwrap_or(raw) >> 8) as u32 + 1;
        let mut p = 0;
        while p < 7 && self.offered >> (4 * p) & 0xf != value {
            p += 1;
        }
        p << 8
    }

    /// The word offered at the knob position word `position`, the last one past the end of the list.
    pub fn at(self, position: i32) -> i32 {
        let mut p = (position >> 8).clamp(0, 7);
        while p > 0 && self.offered >> (4 * p) & 0xf == 0 {
            p -= 1;
        }
        (((self.offered >> (4 * p) & 0xf) as i32) - 1).max(0) << 8
    }
}
