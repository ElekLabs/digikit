use crate::{Control, ControlEvent, EventFlags};
use dkrt_sdk::keys;

/// The kinds of a `dk_input_event` (<dk/platform/input_event.h>, `DK_INPUT_KEY` and `DK_INPUT_ENCODER`).
pub const INPUT_KEY: u32 = 1;
pub const INPUT_ENCODER: u32 = 2;
/// The `control` of a turn of the level encoder (`DK_INPUT_ENCODER_LEVEL`); 0 to 7 are the encoders A to H.
pub const INPUT_ENCODER_LEVEL: u32 = 8;

/// The role of a logical key of <dk/shared/keys.h>: the one table from the keys of a `dk_input_event` to the roles the behaviours act on. A key with no role is [`Control::Other`].
/// Compares and subtracts, not a `match`: a dense match compiles to a jump table in the code section, which the ColdFire image check refuses (the system package links this).
pub fn control_of_key(key: u32) -> Control {
    const ROLES: [(u32, Control); 9] = [
        (keys::YES, Control::Yes),
        (keys::UP, Control::Up),
        (keys::NO, Control::No),
        (keys::LEFT, Control::Left),
        (keys::DOWN, Control::Down),
        (keys::RIGHT, Control::Right),
        (keys::FUNC, Control::Func),
        (keys::SETTINGS, Control::Settings),
        (keys::LEVEL_PUSH, Control::LevelPush),
    ];
    // the numbered keys are consecutive (keys.h): the page keys, the TRIG keys and the encoder clicks
    let run = |first: u32, count: u32| (key >= first && key < first + count).then(|| key - first);
    if let Some(n) = run(keys::PAGE_TRIG, u32::from(crate::PAGE_KEYS)) {
        Control::Page(n as u8)
    } else if let Some(n) = run(keys::TRIG1, 16) {
        Control::Trig(n as u8)
    } else if let Some(n) = run(keys::ENC1, 8) {
        Control::EncoderClick(n as u8)
    } else {
        ROLES
            .iter()
            .find(|role| role.0 == key)
            .map_or(Control::Other, |role| role.1)
    }
}

/// The behaviours' event for the fields of a `dk_input_event`: a key with the firmware's flag bits, or a turn of encoder `control` (the level encoder, or A to H as [`Control::Data`])
/// of `delta` counts, pushed when `coarse`. `None` for another kind or an encoder that does not exist.
pub fn control_event(
    kind: u32,
    control: u32,
    flags: u32,
    delta: i32,
    coarse: bool,
) -> Option<ControlEvent> {
    if kind == INPUT_KEY {
        Some(ControlEvent::key(
            control_of_key(control),
            EventFlags::from_bits(flags as u8),
        ))
    } else if kind == INPUT_ENCODER {
        let role = if control == INPUT_ENCODER_LEVEL {
            Control::Level
        } else if control < INPUT_ENCODER_LEVEL {
            Control::Data(control as u8)
        } else {
            return None;
        };
        Some(ControlEvent::turn(role, delta, coarse, coarse))
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
