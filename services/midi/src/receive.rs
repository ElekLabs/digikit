//! [`Receiver`]: what the MIDI task does with one message. It reads the control that moved ([`Sources`]), gives it to LEARN while that waits for one
//! ([`ControlWord`]), and else to every live mapping of the control: a knob by the call into the firmware ([`StockCall`]), an action by the press of its source.
use crate::control_word::ControlWord;
use crate::mappings::Mappings;
use crate::route::{route, Hit};
use crate::source::Sources;
use crate::stock_call::{deliver, Firmware, StockCall};
use dkrt_abi::parameter::TrackLimits;

/// What the MIDI task works with.
pub struct Receiver<'a> {
    pub sources: &'a Sources,
    pub word: &'a ControlWord,
    pub mappings: &'a Mappings,
    pub calls: &'a StockCall,
}

impl Receiver<'_> {
    /// Carry out one message (status byte and two data bytes). True when it was taken: the firmware's handler does not see it then. `limits` is `None` for a device
    /// without known tracks: then no mapping acts.
    ///
    /// The calls into the firmware are counted as in flight from before the first to after the last. Nothing that may block runs before the count is up or after it
    /// is down.
    #[inline]
    pub fn receive(
        &self,
        message: [u8; 3],
        firmware: &impl Firmware,
        limits: Option<&TrackLimits>,
    ) -> bool {
        let Some(control) = self.sources.read(message) else {
            return false;
        };
        // the control that LEARN waits for does nothing else
        if self.word.catch(&control) {
            self.sources.keep(&control);
            return true;
        }
        // what follows that control is ours too, while its mapping acts or not yet
        let kept = self.sources.keeps(&control);
        let Some(limits) = limits else {
            return kept;
        };
        let (mut from, mut taken, mut calling) = (0, false, false);
        // no mapping: the message leaves at once
        while let Some((slot, hit)) = route(self.mappings, from, &control) {
            match hit {
                Hit::Turn(turn) => {
                    if !calling {
                        calling = true;
                        self.calls.begin();
                    }
                    taken |= deliver(firmware, limits, &turn);
                }
                Hit::Value(raw) => {
                    self.mappings.values().put(slot, raw);
                    taken = true;
                }
                Hit::Press { down, note } => {
                    taken |= self.mappings.presses().press(slot, down, note)
                }
            }
            from = slot + 1;
        }
        if calling {
            self.calls.end();
        }
        taken || kept
    }
}

#[cfg(test)]
mod tests;
