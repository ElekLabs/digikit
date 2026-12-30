//! The stock key timing (finding 202 section 1, **[V]**): the tick every count below is in. Behaviours here never read a clock; the firmware stamps the flags of a
//! [`ControlEvent`](crate::ControlEvent) from these ticks, and a host that replays events counts them the same way.

/// The key tick of all three devices in nanoseconds (17188 x 64 / 132 MHz = 8.3336 ms).
pub const KEY_TICK_NANOS: u32 = 8_333_600;

/// Ticks from the press to the first repeat record (200 ms). The page-key peek starts here.
pub const FIRST_REPEAT_TICKS: u32 = 24;

/// Ticks between two repeat records (66.7 ms).
pub const REPEAT_INTERVAL_TICKS: u32 = 8;

/// Ticks from the press to the sixth repeat record, which sets the hold flag (533 ms).
pub const HOLD_TICKS: u32 = 64;

/// Ticks from the press to the 22nd repeat record, which sets the long-hold flag (1600 ms).
pub const LONG_HOLD_TICKS: u32 = 192;

/// Ticks within which the same key pressed again is a double (267 ms).
pub const DOUBLE_WINDOW_TICKS: u32 = 32;
