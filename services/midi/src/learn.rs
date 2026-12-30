//! [`Learn`]: the lifecycle of LEARN: off, it waits for a knob, then for a control, then for the next knob. Plain code that knows no keys, views or firmware: it takes the
//! knob that was selected, the control that came, the result of the save and the time. It ends on [`stop`](Learn::stop) and after [`TIMEOUT`] without a knob or a
//! control. It keeps the beat of the light of NO too: an owner of its own for the beat costs 82 bytes of code for one user.
use crate::mappings::{Mapping, CC};
use dkrt_abi::provider::Status;

/// The time without a knob or a control after which LEARN ends: 30 s of the block clock (1500 a second).
pub const TIMEOUT: u32 = 30 * 1500;
/// LEARN ends when nobody has asked for its state for 1 s: what shows it is gone, and it must not take knobs unseen. Whether a screen is closed, taken away or
/// unloaded does not matter.
pub const UNHEARD: u32 = 1500;
/// The most that one pass counts towards [`UNHEARD`]: while the UI task is held, nobody can ask either.
const MOST_A_PASS: u32 = 150;
/// The time between two pulses of the light of NO, and the ticks (about 8 ms each) of one pulse.
pub const BLINK_PERIOD: u32 = 750;
pub const BLINK_TICKS: u32 = 30;
/// `LearnState::slot` for none.
pub const NO_SLOT: u8 = 0xff;

/// What LEARN waits for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Stage {
    Off = 0,
    Knob = 1,
    Control = 2,
}

/// What a screen shows of LEARN, as `dk_midi_learn_state` gives it (`dk_midi_learn`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct LearnState {
    pub stage: Stage,
    /// The slot of the last save; [`NO_SLOT`] for none.
    pub slot: u8,
    /// Changes at each start, stop, knob and control.
    pub serial: u16,
    /// 0, or why the last knob or control was refused.
    pub reason: Status,
    /// The selected knob, or the mapping of the last control; without a source until a control came.
    pub mapping: Mapping,
    /// The open parameter page while LEARN is on: its number plus 1; 0 for none. Not LEARN's state: the reader of the state fills it in.
    pub page: u32,
}

const _: () = assert!(core::mem::size_of::<LearnState>() == 28);

#[derive(Debug, PartialEq, Eq)]
pub struct Learn {
    state: LearnState,
    /// The time of the last knob or control, and of the last pulse of the light.
    seen: u32,
    pulsed: u32,
    /// The time of the last pass, and how long nobody has asked.
    passed: u32,
    unheard: u32,
}

impl Default for Learn {
    fn default() -> Learn {
        Learn::new()
    }
}

impl Learn {
    pub const fn new() -> Learn {
        Learn {
            state: LearnState {
                stage: Stage::Off,
                slot: NO_SLOT,
                serial: 0,
                reason: 0,
                mapping: Mapping::NONE,
                page: 0,
            },
            seen: 0,
            pulsed: 0,
            passed: 0,
            unheard: 0,
        }
    }

    pub fn state(&self) -> &LearnState {
        &self.state
    }

    pub fn stage(&self) -> Stage {
        self.state.stage
    }

    /// Begin to wait for a knob. False while LEARN is on: nothing changes.
    pub fn start(&mut self, now: u32) -> bool {
        if self.state.stage != Stage::Off {
            return false;
        }
        self.enter(Stage::Knob);
        self.state.slot = NO_SLOT;
        self.state.reason = 0;
        self.state.mapping = Mapping::NONE;
        self.seen = now;
        self.passed = now;
        self.unheard = 0;
        // the first pulse comes with the next tick
        self.pulsed = now.wrapping_sub(BLINK_PERIOD);
        true
    }

    /// What shows LEARN asked for the state.
    pub fn heard(&mut self) {
        self.unheard = 0;
    }

    pub fn stop(&mut self) {
        if self.state.stage != Stage::Off {
            self.enter(Stage::Off);
        }
    }

    /// The knob that the user named, or why it cannot be mapped. A knob is selected (the same again, or another); a refusal selects nothing.
    pub fn select(&mut self, knob: Result<Mapping, Status>, now: u32) {
        if self.state.stage == Stage::Off {
            return;
        }
        self.seen = now;
        self.state.slot = NO_SLOT;
        match knob {
            Ok(mapping) => {
                self.enter(Stage::Control);
                self.state.mapping = mapping;
                self.state.reason = 0;
            }
            Err(status) => {
                self.enter(Stage::Knob);
                self.state.mapping = Mapping::NONE;
                self.state.reason = status;
            }
        }
    }

    /// The control change `number` on `channel` for the selected knob. True when [`state`](Learn::state) now has a mapping to save; its result goes to
    /// [`saved`](Learn::saved). LEARN waits for the next knob from here, also if the save is refused.
    pub fn take(&mut self, channel: u8, number: u8, now: u32) -> bool {
        if self.state.stage != Stage::Control {
            return false;
        }
        self.seen = now;
        self.enter(Stage::Knob);
        self.state.mapping.number = u16::from(number);
        self.state.mapping.source = CC << 4 | (channel & 0xf);
        true
    }

    /// The slot of the save of the mapping, or why it was refused.
    pub fn saved(&mut self, slot: Result<u32, Status>) {
        match slot {
            Ok(slot) => {
                self.state.reason = 0;
                self.state.slot = slot as u8;
            }
            Err(status) => {
                self.state.reason = status;
                self.state.slot = NO_SLOT;
            }
        }
    }

    /// Once per UI pass: the two time-outs. True when the light of NO is to be pulsed.
    pub fn tick(&mut self, now: u32) -> bool {
        if self.state.stage == Stage::Off {
            return false;
        }
        self.unheard += now.wrapping_sub(self.passed).min(MOST_A_PASS);
        self.passed = now;
        if now.wrapping_sub(self.seen) >= TIMEOUT || self.unheard >= UNHEARD {
            self.stop();
            return false;
        }
        if now.wrapping_sub(self.pulsed) < BLINK_PERIOD {
            return false;
        }
        self.pulsed = now;
        true
    }

    fn enter(&mut self, stage: Stage) {
        self.state.stage = stage;
        self.state.serial = self.state.serial.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests;
