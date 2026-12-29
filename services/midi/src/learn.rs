//! [`Learn`]: the owner of LEARN: off, it waits for a knob, then for a control. Its decisions are plain code: it takes the key events, the knob that a press named, the
//! control that came and the time, and the save is passed in. It ends on a tap of NO, after [`TIMEOUT`] without a press or a control, and on [`stop`](Learn::stop).
use crate::mappings::{Mapping, CC};
use dkrt_abi::provider::Status;
use dkrt_sdk::input::{
    INPUT_FLAG_DOWN, INPUT_FLAG_FUNC, INPUT_FLAG_HOLD, INPUT_FLAG_LONG_HOLD, INPUT_FLAG_REPEAT,
    INPUT_FLAG_TAP,
};

/// The time without a press or a control after which LEARN ends: 30 s of the block clock (1500 a second).
pub const TIMEOUT: u32 = 30 * 1500;
/// The time between two pulses of the light of NO, and the ticks (about 8 ms each) of one pulse.
pub const BLINK_PERIOD: u32 = 750;
pub const BLINK_TICKS: u32 = 30;
/// The data knobs of a page.
pub const KNOBS: u32 = 8;
/// `Outcome::slot` for none.
pub const NO_SLOT: u8 = 0xff;

/// What LEARN waits for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Stage {
    #[default]
    Off = 0,
    Knob = 1,
    Control = 2,
}

/// The ids of the keys that LEARN reads, in the firmware's key events: the push of data knob A (B to H follow) and NO.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyIds {
    pub first_push: u32,
    pub no: u32,
}

/// What a key event is for LEARN.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    /// Not for LEARN: the event goes on.
    Pass,
    /// A new press of data knob N: LEARN takes it, with its repeats and release.
    Knob(u32),
    /// The tap of NO that ends LEARN. The event goes on.
    Ended,
}

/// The state that a screen shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Outcome {
    /// 0, or why the last press or control was refused.
    pub reason: Status,
    /// The slot of the last save; [`NO_SLOT`] for none.
    pub slot: u8,
    /// Counts the presses and controls that were handled.
    pub serial: u16,
}

#[derive(Debug)]
pub struct Learn {
    stage: Stage,
    /// The selected knob, or the mapping saved last; without a source until a control came.
    mapping: Mapping,
    outcome: Outcome,
    /// The time of the last press or control, and of the last pulse of the light.
    seen: u32,
    pulsed: u32,
    /// The keys that are down, by id below 64: known also while LEARN is off.
    down: u64,
    /// NO is down, and can still be a tap.
    tap: bool,
}

impl Default for Learn {
    fn default() -> Learn {
        Learn::new()
    }
}

impl Learn {
    pub const fn new() -> Learn {
        Learn {
            stage: Stage::Off,
            mapping: Mapping::NONE,
            outcome: Outcome {
                reason: 0,
                slot: NO_SLOT,
                serial: 0,
            },
            seen: 0,
            pulsed: 0,
            down: 0,
            tap: false,
        }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn mapping(&self) -> &Mapping {
        &self.mapping
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// Begin to wait for a knob. While LEARN is on it changes nothing.
    pub fn start(&mut self, now: u32) {
        if self.stage != Stage::Off {
            return;
        }
        self.stage = Stage::Knob;
        self.mapping = Mapping::NONE;
        self.outcome = Outcome {
            reason: 0,
            slot: NO_SLOT,
            serial: self.outcome.serial.wrapping_add(1),
        };
        self.seen = now;
        // the first pulse comes with the next tick
        self.pulsed = now.wrapping_sub(BLINK_PERIOD);
        self.tap = false;
    }

    pub fn stop(&mut self) {
        if self.stage != Stage::Off {
            self.stage = Stage::Off;
            self.outcome.serial = self.outcome.serial.wrapping_add(1);
        }
    }

    /// One key event of the panel, `code` the key's id and `flags` the firmware's.
    pub fn key(&mut self, ids: KeyIds, code: u32, flags: u32) -> Key {
        let press = flags & INPUT_FLAG_DOWN != 0;
        let new_down = press && flags & INPUT_FLAG_REPEAT == 0;
        let bit = if code < 64 { 1u64 << code } else { 0 };
        let others = self.down & !bit;
        if press {
            self.down |= bit;
        } else {
            self.down &= !bit;
        }
        if code == ids.no {
            if new_down {
                self.tap = flags & INPUT_FLAG_FUNC == 0 && others == 0;
            } else if flags & (INPUT_FLAG_HOLD | INPUT_FLAG_LONG_HOLD) != 0 {
                self.tap = false;
            } else if !press {
                // a release without the tap flag: another key was pressed after NO
                let tap = core::mem::replace(&mut self.tap, false) && flags & INPUT_FLAG_TAP != 0;
                if tap && self.stage != Stage::Off {
                    self.stop();
                    return Key::Ended;
                }
            }
            return Key::Pass;
        }
        let knob = code.wrapping_sub(ids.first_push);
        if new_down {
            // another key with NO down: no tap of NO
            self.tap = false;
            if knob < KNOBS && self.stage != Stage::Off {
                return Key::Knob(knob);
            }
        }
        Key::Pass
    }

    /// The knob that a press named, or why it cannot be mapped. A knob is selected (the same again, or another); a refused press selects nothing.
    pub fn press(&mut self, knob: Result<Mapping, Status>, now: u32) {
        if self.stage == Stage::Off {
            return;
        }
        self.seen = now;
        self.outcome.slot = NO_SLOT;
        self.outcome.serial = self.outcome.serial.wrapping_add(1);
        match knob {
            Ok(mapping) => {
                self.stage = Stage::Control;
                self.mapping = mapping;
                self.outcome.reason = 0;
            }
            Err(status) => {
                self.stage = Stage::Knob;
                self.mapping = Mapping::NONE;
                self.outcome.reason = status;
            }
        }
    }

    /// The control that came for the selected knob: `save` gets the mapping and gives its slot. Then LEARN waits for the next knob, also after a refusal.
    pub fn control(
        &mut self,
        channel: u8,
        number: u8,
        now: u32,
        save: impl FnOnce(&Mapping) -> Result<u32, Status>,
    ) {
        if self.stage != Stage::Control {
            return;
        }
        self.seen = now;
        self.stage = Stage::Knob;
        self.mapping.number = u16::from(number);
        self.mapping.source = CC << 4 | (channel & 0xf);
        self.outcome.serial = self.outcome.serial.wrapping_add(1);
        match save(&self.mapping) {
            Ok(slot) => {
                self.outcome.reason = 0;
                self.outcome.slot = slot as u8;
            }
            Err(status) => {
                self.outcome.reason = status;
                self.outcome.slot = NO_SLOT;
            }
        }
    }

    /// Once per UI pass. True when the light of NO is to be pulsed.
    pub fn tick(&mut self, now: u32) -> bool {
        if self.stage == Stage::Off {
            return false;
        }
        if now.wrapping_sub(self.seen) >= TIMEOUT {
            self.stop();
            return false;
        }
        if now.wrapping_sub(self.pulsed) < BLINK_PERIOD {
            return false;
        }
        self.pulsed = now;
        true
    }
}

#[cfg(test)]
mod tests;
