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
