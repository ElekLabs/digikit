/// Which control an event comes from, by role and not by device id (the id tables of the three devices differ, finding 202 section 1; `devices/*.toml` maps them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Up,
    Down,
    Left,
    Right,
    Yes,
    No,
    Func,
    Settings,
    /// The push of the level encoder.
    LevelPush,
    /// A TRIG key, 0 to 15.
    Trig(u8),
    /// A page key, 0 to 5.
    Page(u8),
    /// The click of one of the encoders 1 to 8 (index 0 to 7).
    EncoderClick(u8),
    /// The turn of the level encoder.
    Level,
    /// The turn of encoder 1 to 8 (index 0 to 7).
    Data(u8),
    /// Any other key.
    Other,
}

/// The keys that can be held: one slot each for [`Control::key_slot`].
pub const KEY_SLOTS: usize = 9 + 16 + 6 + 8 + 1;

impl Control {
    /// The place of this key among the keys that can be held (a press and its release), or `None` for a turn (the level encoder and encoders 1 to 8 are never held).
    /// All keys of `Other` share one place; an index past the range of its role has none.
    pub const fn key_slot(&self) -> Option<usize> {
        match *self {
            Control::Up => Some(0),
            Control::Down => Some(1),
            Control::Left => Some(2),
            Control::Right => Some(3),
            Control::Yes => Some(4),
            Control::No => Some(5),
            Control::Func => Some(6),
            Control::Settings => Some(7),
            Control::LevelPush => Some(8),
            Control::Trig(n) if n < 16 => Some(9 + n as usize),
            Control::Page(n) if n < 6 => Some(25 + n as usize),
            Control::EncoderClick(n) if n < 8 => Some(31 + n as usize),
            Control::Other => Some(39),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
