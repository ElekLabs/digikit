//! `dk_input_event` of `<dk/platform/input_event.h>`.

use dkrt_input_keys::KeyFlags;
use dkrt_sdk::input;

/// The event a view's `input` callback gets: the same layout as the C struct.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // the fields are read by the module's callback
pub struct InputEvent {
    kind: u32,
    control: u32,
    flags: u32,
    delta: i32,
    coarse: u32,
}

impl InputEvent {
    /// The field offsets in the order of the C struct, for the layout test.
    pub const OFFSETS: [usize; 5] = [
        core::mem::offset_of!(InputEvent, kind),
        core::mem::offset_of!(InputEvent, control),
        core::mem::offset_of!(InputEvent, flags),
        core::mem::offset_of!(InputEvent, delta),
        core::mem::offset_of!(InputEvent, coarse),
    ];

    /// A key: `key` is the logical key; `flags` are the firmware's bits of its key event (down, FUNC, double, repeat, tap, hold, long hold) and no others.
    pub const fn key(key: u32, flags: KeyFlags) -> Self {
        Self {
            kind: input::INPUT_KEY,
            control: key,
            flags: flags.event_bits(),
            delta: 0,
            coarse: 0,
        }
    }

    /// An encoder turn: `encoder` 0 to 7 (8 the level encoder), `delta` detents, `coarse` the coarse flag as given. `func`: FUNC is held (the firmware's encoder event has no flag of its own; the
    /// pool asks core/input's capture), the only bit an encoder event has.
    pub const fn encoder(encoder: u32, delta: i32, coarse: u32, func: bool) -> Self {
        Self {
            kind: input::INPUT_ENCODER,
            control: encoder,
            flags: if func { input::INPUT_FLAG_FUNC } else { 0 },
            delta,
            coarse,
        }
    }
}
