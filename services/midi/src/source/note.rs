//! A note on or off. A note on with velocity 0 is a note off.
use super::Value;

pub(super) fn read(on: bool, number: u8, velocity: u8) -> (u16, Value) {
    (u16::from(number), Value::Key(on && velocity != 0))
}
