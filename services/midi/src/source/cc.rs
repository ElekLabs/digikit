//! A control change that is a control of its own: its number and its 7-bit value.
use super::Value;

pub(super) fn read(number: u8, value: u8) -> (u16, Value) {
    (u16::from(number), Value::Level(value))
}

/// Whether LEARN may take a control change number. Not the mode messages (120 to 127): a mapping saved by hand may use them.
pub(super) fn is_learnable(number: u8) -> bool {
    number < 120
}
