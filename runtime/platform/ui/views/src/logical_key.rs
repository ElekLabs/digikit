//! The logical key of a panel code.

extern "C" {
    /// `panel_keys.c` on the device (the host test has its own): the logical key for a panel code, 0 (`DK_KEY_NONE`) for a code with no name.
    fn ui_key_of_code(code: u32) -> u32;
}

/// A logical key (`dk_key` of `<dk/shared/keys.h>`) that has a name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LogicalKey(u32);

impl LogicalKey {
    /// The key of a panel code, or `None` for a code that has no name.
    pub fn of_code(code: u32) -> Option<Self> {
        // SAFETY: a pure C function of its argument.
        match unsafe { ui_key_of_code(code) } {
            0 => None,
            key => Some(Self(key)),
        }
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}
