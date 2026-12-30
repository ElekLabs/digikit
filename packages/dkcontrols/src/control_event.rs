use crate::{Control, EventFlags};

/// One input event for the behaviours: a key (with the stock flags) or an encoder turn (a signed delta, coarse and pushed).
///
/// Intended mapping to the C `dk_input_event` (milestone A owns that header; not touched here): `control` from the key id through the device's id table, `flags` the new
/// flags word (the bits of [`EventFlags`]), `delta` the signed encoder counts (the unit of finding 201; the one place that says it is `<dk/platform/input_event.h>`) and `coarse` the coarse byte the firmware event already carries, `pushed` the level or
/// data encoder's push state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlEvent {
    control: Control,
    flags: EventFlags,
    delta: i32,
    coarse: bool,
    pushed: bool,
}

impl ControlEvent {
    /// A key event with its flags word.
    pub const fn key(control: Control, flags: EventFlags) -> ControlEvent {
        ControlEvent {
            control,
            flags,
            delta: 0,
            coarse: false,
            pushed: false,
        }
    }

    /// An encoder turn of `delta` signed counts.
    pub const fn turn(control: Control, delta: i32, coarse: bool, pushed: bool) -> ControlEvent {
        ControlEvent {
            control,
            flags: EventFlags::from_bits(0),
            delta,
            coarse,
            pushed,
        }
    }

    pub const fn control(&self) -> Control {
        self.control
    }

    pub const fn flags(&self) -> EventFlags {
        self.flags
    }

    pub const fn delta(&self) -> i32 {
        self.delta
    }

    pub const fn coarse(&self) -> bool {
        self.coarse
    }

    pub const fn pushed(&self) -> bool {
        self.pushed
    }

    /// A down record of any kind, repeats included.
    pub const fn down(&self) -> bool {
        self.flags.down()
    }

    /// The first down record of a press: down and not a repeat.
    pub const fn first_press(&self) -> bool {
        self.flags.down() && !self.flags.repeat()
    }

    /// A release that counts as a tap (up, tap flag).
    pub const fn tap(&self) -> bool {
        !self.flags.down() && self.flags.tap()
    }

    pub const fn func(&self) -> bool {
        self.flags.func()
    }
}

#[cfg(test)]
mod tests;
