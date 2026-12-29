//! The verbs of LEARN on the service: what [`Learn`](crate::learn::Learn) decides, over the firmware and the save that exists.
use super::{Host, Midi};
use crate::learn::{Key, Outcome, Stage, BLINK_TICKS};
use crate::mappings::Mapping;
use crate::midi::calls::{on_ui_task, ANY_SLOT};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;

/// What a screen shows of LEARN (`dk_midi_learn`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct LearnState {
    pub stage: u8,
    pub slot: u8,
    pub serial: u16,
    pub reason: Status,
    pub mapping: Mapping,
}

const _: () = assert!(core::mem::size_of::<LearnState>() == 24);

impl<H: Host> Midi<H> {
    /// Turn LEARN on; while it is on this changes nothing.
    pub fn learn_start<C: CoreApi>(&mut self, core: &C) -> Result<(), Status> {
        self.open(core)?;
        self.learn.start(self.host.now());
        Ok(())
    }

    /// Turn LEARN off; while it is off this changes nothing.
    pub fn learn_stop<C: CoreApi>(&mut self, core: &C) -> Result<(), Status> {
        on_ui_task(core)?;
        self.learn.stop();
        self.host.word().disarm();
        Ok(())
    }

    pub fn learn_state<C: CoreApi>(&self, core: &C) -> Result<LearnState, Status> {
        on_ui_task(core)?;
        let Outcome {
            reason,
            slot,
            serial,
        } = self.learn.outcome();
        Ok(LearnState {
            stage: self.learn.stage() as u8,
            slot,
            serial,
            reason,
            mapping: *self.learn.mapping(),
        })
    }

    /// One key event of the panel, in the UI task. True to take it: a new press of a data knob while LEARN is on.
    pub fn learn_key<C: CoreApi>(&mut self, core: &C, code: u32, flags: u32) -> bool {
        let Some(ids) = self.host.keys(core) else {
            return false;
        };
        match self.learn.key(ids, code, flags) {
            Key::Pass => false,
            Key::Ended => {
                self.host.word().disarm();
                false
            }
            Key::Knob(n) => {
                let knob = self
                    .open(core)
                    .and_then(|limits| self.knob(core, limits, n));
                let now = self.host.now();
                let selected = knob.is_ok();
                self.learn.press(knob, now);
                // a control that came for the knob before is dropped
                if selected {
                    self.host.word().arm();
                } else {
                    self.host.word().disarm();
                }
                true
            }
        }
    }

    /// Once per UI pass: the control that the MIDI task caught, the time-out and the light.
    pub fn learn_tick<C: CoreApi>(&mut self, core: &C) {
        if self.learn.stage() == Stage::Off {
            return;
        }
        let now = self.host.now();
        if let Some((channel, number)) = self.host.word().take() {
            let mut learn = core::mem::take(&mut self.learn);
            learn.control(channel, number, now, |m| self.save(core, m, ANY_SLOT));
            self.learn = learn;
        }
        if self.learn.tick(now) {
            self.host.light(core, BLINK_TICKS);
        } else if self.learn.stage() == Stage::Off {
            self.host.word().disarm();
        }
    }
}

#[cfg(test)]
mod tests;
