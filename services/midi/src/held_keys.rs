//! [`HeldKeys`]: what LEARN reads of the panel's key events: the press of a data knob, and the tap of NO. It knows no LEARN: it sees every event, also while LEARN is off.
//!
//! The release and the repeats of a press that the service takes are the key walk's to keep from everyone else (`core/input`), so nothing is kept for them here.
use dkrt_sdk::input::{
    INPUT_FLAG_DOWN, INPUT_FLAG_FUNC, INPUT_FLAG_HOLD, INPUT_FLAG_LONG_HOLD, INPUT_FLAG_REPEAT,
    INPUT_FLAG_TAP,
};

/// The data knobs of a page.
pub const KNOBS: u32 = 8;

/// The ids of the keys that LEARN reads, in the firmware's key events: the push of data knob A (B to H follow) and NO.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyIds {
    pub first_push: u32,
    pub no: u32,
}

/// What a key event says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    /// Nothing of LEARN.
    Other,
    /// A new plain press of data knob N: no other key is down.
    Knob(u32),
    /// NO was tapped: pressed alone, released without a hold and without another key.
    No,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct HeldKeys {
    /// The keys that are down, a bit for each id below 64.
    down: [u32; 2],
    /// NO was pressed alone and nothing was pressed since: its release can be a tap.
    tap: bool,
}

impl HeldKeys {
    pub const fn new() -> HeldKeys {
        HeldKeys {
            down: [0; 2],
            tap: false,
        }
    }

    /// The release of a NO that is down now is no tap.
    pub fn drop_tap(&mut self) {
        self.tap = false;
    }

    /// One key event of the panel, `code` the key's id and `flags` the firmware's.
    pub fn event(&mut self, ids: KeyIds, code: u32, flags: u32) -> Press {
        let press = flags & INPUT_FLAG_DOWN != 0;
        let new_down = press && flags & INPUT_FLAG_REPEAT == 0;
        let mut own = [0u32; 2];
        if code < 64 {
            let word = (code >> 5) as usize & 1;
            own[word] = 1 << (code & 31);
            if press {
                self.down[word] |= own[word];
            } else {
                self.down[word] &= !own[word];
            }
        }
        if new_down {
            // no other key is down, and no FUNC
            let plain = self.down == own && flags & INPUT_FLAG_FUNC == 0;
            self.tap = plain && code == ids.no;
            let knob = code.wrapping_sub(ids.first_push);
            if plain && knob < KNOBS {
                return Press::Knob(knob);
            }
        } else if code == ids.no {
            if flags & (INPUT_FLAG_HOLD | INPUT_FLAG_LONG_HOLD) != 0 {
                self.tap = false;
            } else if !press {
                // a release without the tap flag: another key was pressed after NO
                let tap = core::mem::replace(&mut self.tap, false);
                if tap && flags & INPUT_FLAG_TAP != 0 {
                    return Press::No;
                }
            }
        }
        Press::Other
    }
}

#[cfg(test)]
mod tests;
