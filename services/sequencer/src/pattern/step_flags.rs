//! `StepFlags`: the flag word of a step (the u16 the record starts a step's data with, finding 205 section 5b, finding 213 sections 3 and 7), and what the service reads from it.
//!
//! Bit 0 is the trig. The bits 0x80, 0x100, 0x200 and 0x400 are the step's own trig-on values and 0x800, 0x1000, 0x2000 and 0x4000 their override bits. The firmware's mute setter leaves the trig on, the four own bits off and the four
//! override bits on; a trig placed on the panel carries own bits (0x381) and no override. Only what the setter writes is "muted" here.
const TRIG: u16 = 0x0001;
const OWN: u16 = 0x0780;
const OVERRIDE: u16 = 0x7800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepFlags(u16);

impl StepFlags {
    pub const fn new(word: u16) -> StepFlags {
        StepFlags(word)
    }

    /// The step carries a trig.
    pub const fn trig(self) -> bool {
        self.0 & TRIG != 0
    }

    /// The step carries a trig that the mute setter muted: no own bit, every override bit.
    pub const fn muted(self) -> bool {
        self.trig() && self.0 & OWN == 0 && self.0 & OVERRIDE == OVERRIDE
    }
}
