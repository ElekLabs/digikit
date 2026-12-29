//! `SettingsReply`: a settings call's answer as it crosses the boundary of a service file: the status word itself, so a caller pays for a `Refusal` only where it reads the reason.
use crate::settings_refusal::Refusal;

/// The length of a read or 0, or a refusal's status (negative).
#[must_use]
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsReply(i32);

impl SettingsReply {
    #[inline]
    pub const fn new(status: i32) -> SettingsReply {
        SettingsReply(status)
    }

    pub const fn of(result: Result<u32, Refusal>) -> SettingsReply {
        SettingsReply(Refusal::status_of(result))
    }

    #[inline]
    pub const fn status(self) -> i32 {
        self.0
    }

    /// Was the call done?
    #[inline]
    pub const fn is_ok(self) -> bool {
        self.0 >= 0
    }

    /// Did a read give a value of `len` bytes?
    #[inline]
    pub const fn holds(self, len: usize) -> bool {
        self.0 >= 0 && self.0 as usize == len
    }

    /// The length or 0, or why the call did nothing.
    pub const fn result(self) -> Result<u32, Refusal> {
        Refusal::of_status(self.0)
    }
}
