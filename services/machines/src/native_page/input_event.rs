/// `dk_input_event` (sdk/include/dk/platform/input_event.h), as a canvas page gets it: an encoder turn of a LOCAL control. `flags` is the FUNC bit while FUNC is held and no other bit, as for a view of core/ui (`<dk/platform/input_event.h>`). The track is not in the event: it is the page state's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct InputEvent {
    kind: u32,
    control: u32,
    flags: u32,
    delta: i32,
    coarse: u32,
}

pub const INPUT_EVENT_BYTES: usize = 20;

impl InputEvent {
    /// The turn of the local control `control` by `delta` detents; `func`: FUNC is held (`key_capture::func_held`).
    pub const fn encoder(control: u32, delta: i32, coarse: bool, func: bool) -> Self {
        InputEvent {
            kind: dkrt_sdk::input::INPUT_ENCODER,
            control,
            flags: if func {
                dkrt_sdk::input::INPUT_FLAG_FUNC
            } else {
                0
            },
            delta,
            coarse: coarse as u32,
        }
    }

    /// The event as the ColdFire lays it out in memory (big endian).
    pub fn to_bytes(&self) -> [u8; INPUT_EVENT_BYTES] {
        let mut out = [0u8; INPUT_EVENT_BYTES];
        for (i, w) in [
            self.kind,
            self.control,
            self.flags,
            self.delta as u32,
            self.coarse,
        ]
        .iter()
        .enumerate()
        {
            out[4 * i..4 * i + 4].copy_from_slice(&w.to_be_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests;
