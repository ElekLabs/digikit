//! `TrigBuild`: one call of the audio-track trig builder, as the relay frame holds it (finding 194 section 3).
//!
//! The builder is cdecl `Event *f(i32 track, void *pattern, void *ctx, i32 step, void *event_or_0, Time *out_time, Swing *out_swing)`. The relay site is the call in the
//! per-track loop of the vector 121 handler (0x400d8200 in the firmware of finding 194), so the frame is the handler's, before the call pushes a return address. The handler pushed the seven arguments
//! last first, so the word at the site's stack pointer is the first one:
//!
//! | Word | Pushed by the handler | Argument |
//! | --- | --- | --- |
//! | 0 | `move.l d7,-(sp)` (0x400d81fe), the loop counter | track |
//! | 1 | `move.l d0,-(sp)` | pattern |
//! | 2 | `move.l a1,-(sp)` | ctx (the kit) |
//! | 3 | `move.l d1,-(sp)`, the step byte | step |
//! | 4 | `clr.l -(sp)` | event_or_0 |
//! | 5 | `move.l d6,-(sp)` | out_time |
//! | 6 | `pea (0x64,sp)` | out_swing |
//!
//! Where the firmware passes six words (no swing); `from_frame` reads only word 0.
//!
//! The builder's result is in `d0` after the call: the event for the step, or 0 when the trig is suppressed. A `Consumed` action stands for the call and its result.
use dkrt_abi::site_frame::SiteFrame;

/// The word of the handler's pushes that holds the track (the first argument); the others are the pattern at 1 and the step at 3 (every device's builder takes these first four words alike).
const WORD_TRACK: usize = 0;
const WORD_STEP: usize = 3;

/// One builder call.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TrigBuild {
    track: u32,
    step: u32,
    pass: u32,
}

impl TrigBuild {
    /// What the builder returns for "no event": the trig is suppressed (a skip, a condition or a probability test the stock code makes; finding 194).
    pub const NO_EVENT: u32 = 0;

    /// The call the frame holds: the site must be the handler's call of the builder.
    pub fn from_frame(frame: &SiteFrame) -> TrigBuild {
        TrigBuild {
            track: frame.stack_word(WORD_TRACK),
            // the handler pushes the step byte as a long
            step: frame.stack_word(WORD_STEP) & 0xff,
            pass: 0,
        }
    }

    /// The same call with the pass number of its track (the firmware's pass counter, read by the caller: `PassCounters`).
    pub fn at_pass(self, pass: u32) -> TrigBuild {
        TrigBuild { pass, ..self }
    }

    /// The track index (0 based).
    pub fn track(&self) -> u32 {
        self.track
    }

    /// The step the builder is asked for (0 based, the low byte of the step word).
    pub fn step(&self) -> u32 {
        self.step
    }

    /// The pass number of the track (`at_pass`; 0 until set).
    pub fn pass(&self) -> u32 {
        self.pass
    }
}

#[cfg(test)]
mod tests;
