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

/// The role of each logical key, by key number.
const BY_KEY: [Control; dkrt_sdk::keys::LEVEL_PUSH as usize + 1] = {
    use dkrt_sdk::keys as k;
    let mut table = [Control::Other; k::LEVEL_PUSH as usize + 1];
    table[k::UP as usize] = Control::Up;
    table[k::DOWN as usize] = Control::Down;
    table[k::LEFT as usize] = Control::Left;
    table[k::RIGHT as usize] = Control::Right;
    table[k::YES as usize] = Control::Yes;
    table[k::NO as usize] = Control::No;
    table[k::FUNC as usize] = Control::Func;
    table[k::SETTINGS as usize] = Control::Settings;
    table[k::LEVEL_PUSH as usize] = Control::LevelPush;
    let mut n = 0;
    while n < 16 {
        table[(k::TRIG1 as usize) + n] = Control::Trig(n as u8);
        n += 1;
    }
    n = 0;
    while n < 6 {
        table[(k::PAGE_TRIG as usize) + n] = Control::Page(n as u8);
        n += 1;
    }
    n = 0;
    while n < 8 {
        table[(k::ENC1 as usize) + n] = Control::EncoderClick(n as u8);
        n += 1;
    }
    table
};

impl Control {
    /// The role of the logical key `key` (`dk_key` of <dk/shared/keys.h>, `dkrt_sdk::keys`): the page keys are the six parameter page keys, an encoder click is `ENC1` to `ENC8`; a key with no
    /// role here (and `NONE`) is `Other`. A table, not a `match`: the ColdFire build turns a dense `match` into a jump table inside the code, which the ISA check of `patchkit build` refuses.
    pub const fn from_key(key: u32) -> Control {
        if (key as usize) < BY_KEY.len() {
            BY_KEY[key as usize]
        } else {
            Control::Other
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
        // if-let chains, not a `match`: a dense match becomes a PC-relative jump table, which is not ColdFire code
        if let Control::Up = *self {
            Some(0)
        } else if let Control::Down = *self {
            Some(1)
        } else if let Control::Left = *self {
            Some(2)
        } else if let Control::Right = *self {
            Some(3)
        } else if let Control::Yes = *self {
            Some(4)
        } else if let Control::No = *self {
            Some(5)
        } else if let Control::Func = *self {
            Some(6)
        } else if let Control::Settings = *self {
            Some(7)
        } else if let Control::LevelPush = *self {
            Some(8)
        } else if let Control::Trig(n) = *self {
            if n < 16 {
                Some(9 + n as usize)
            } else {
                None
            }
        } else if let Control::Page(n) = *self {
            if n < 6 {
                Some(25 + n as usize)
            } else {
                None
            }
        } else if let Control::EncoderClick(n) = *self {
            if n < 8 {
                Some(31 + n as usize)
            } else {
                None
            }
        } else if let Control::Other = *self {
            Some(39)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
