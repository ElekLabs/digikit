//! Who runs now on the DSP, as the byte of the reply record says it (`[dsp.reply]` `who`).

use crate::gen_reply::{WHO_EFFECT, WHO_ROUTES};

/// One value of the byte. `Unknown` is 0 (nothing of ours runs, or the service file does not say: the byte cannot tell them apart) and every value
/// that is not a byte (a core from before the layout has an address in that place).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    Unknown,
    /// A machine: its row in the voices registry.
    Machine {
        row: u32,
    },
    /// An effect: its row in the effect table and the route it runs on (0 master, 1 send).
    Effect {
        row: u32,
        route: u32,
    },
}

impl Who {
    pub const fn of(value: u32) -> Who {
        let effect = WHO_EFFECT as u32;
        let routes = WHO_ROUTES as u32;
        match value {
            0 => Who::Unknown,
            v if v > 0xff => Who::Unknown,
            v if v < effect => Who::Machine { row: v - 1 },
            v => Who::Effect {
                row: (v - effect) / routes,
                route: (v - effect) % routes,
            },
        }
    }
}
