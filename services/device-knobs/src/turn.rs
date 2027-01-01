//! [`Turn`]: where a turn of a knob goes now: into the sound, or into a step of the pattern.
use dkrt_abi::platform::DeviceProfile;
use dkrt_sdk::keys::{TRIG1, TRIG16};

use crate::host::Host;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    /// The sound takes it.
    Sound = 0,
    /// Live recording writes it into steps.
    Recorded = 1,
    /// A TRIG is held in grid recording: it goes into that step.
    Step = 2,
}

impl Turn {
    /// Where a turn goes on the device `device`, as `host` has it now.
    pub fn now(host: &impl Host, device: u32) -> Turn {
        if host.live_recording() {
            return Turn::Recorded;
        }
        let held = host.grid_recording()
            && DeviceProfile::by_id(device).is_some_and(|p| {
                (TRIG1..=TRIG16)
                    .map(|key| p.key_code(key))
                    .any(|id| id != 0 && host.key_down(id))
            });
        if held {
            Turn::Step
        } else {
            Turn::Sound
        }
    }
}

#[cfg(test)]
mod tests;
