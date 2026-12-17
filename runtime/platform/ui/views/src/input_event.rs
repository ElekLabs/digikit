//! `dk_input_event` of `<dk/platform/input_event.h>`.

/// The event a view's `input` callback gets: the same layout as the C struct.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // the fields are read by the module's callback
pub struct InputEvent {
    kind: u32,
    control: u32,
    pressed: u32,
    delta: i32,
    coarse: u32,
}

const KIND_KEY: u32 = 1;
const KIND_ENCODER: u32 = 2;

impl InputEvent {
    /// The field offsets in the order of the C struct, for the layout test.
    pub const OFFSETS: [usize; 5] = [
        core::mem::offset_of!(InputEvent, kind),
        core::mem::offset_of!(InputEvent, control),
        core::mem::offset_of!(InputEvent, pressed),
        core::mem::offset_of!(InputEvent, delta),
        core::mem::offset_of!(InputEvent, coarse),
    ];

    /// A key: `key` is the logical key, `pressed` a press (else a release).
    pub const fn key(key: u32, pressed: bool) -> Self {
        Self {
            kind: KIND_KEY,
            control: key,
            pressed: pressed as u32,
            delta: 0,
            coarse: 0,
        }
    }

    /// An encoder turn: `encoder` 0 to 7, `delta` detents, `coarse` the coarse flag as given.
    pub const fn encoder(encoder: u32, delta: i32, coarse: u32) -> Self {
        Self {
            kind: KIND_ENCODER,
            control: encoder,
            pressed: 0,
            delta,
            coarse,
        }
    }
}
