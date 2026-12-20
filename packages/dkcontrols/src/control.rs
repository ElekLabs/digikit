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
    /// The role of the logical key `key` (`dk_key` of <dk/shared/keys.h>, `dkrt_sdk::keys`): the page keys are the six parameter page keys, an encoder click is `ENC1` to `ENC8`; a key with no
    /// role here (and `NONE`) is `Other`.
    pub const fn from_key(key: u32) -> Control {
        use dkrt_sdk::keys as k;
        match key {
            k::UP => Control::Up,
            k::DOWN => Control::Down,
            k::LEFT => Control::Left,
            k::RIGHT => Control::Right,
            k::YES => Control::Yes,
            k::NO => Control::No,
            k::FUNC => Control::Func,
            k::SETTINGS => Control::Settings,
            k::LEVEL_PUSH => Control::LevelPush,
            k::TRIG1..=k::TRIG16 => Control::Trig((key - k::TRIG1) as u8),
            k::PAGE_TRIG..=k::MOD => Control::Page((key - k::PAGE_TRIG) as u8),
            k::ENC1..=k::ENC8 => Control::EncoderClick((key - k::ENC1) as u8),
            _ => Control::Other,
        }
    }

    /// The turn control `encoder` of a `dk_input_event` of kind encoder: 0 (A) to 7 (H), or the level encoder. `None` for any other number.
    pub const fn from_encoder(encoder: u32) -> Option<Control> {
        match encoder {
            0..=7 => Some(Control::Data(encoder as u8)),
            dkrt_sdk::input::INPUT_ENCODER_LEVEL => Some(Control::Level),
            _ => None,
        }
    }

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
