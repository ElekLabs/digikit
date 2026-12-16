//! The key code of an event as the firmware's walker carries it.

use crate::firmware_key::FirmwareKey;

/// The code of a key event (`KeyEvent` +0xc). It names a key of the table when it is below [`crate::KEYS`]; any other code is passed on untracked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PanelCode(u32);

impl PanelCode {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }

    /// The key of the capture table this code names, or `None` for a code the table has no entry for.
    pub const fn tracked(self) -> Option<FirmwareKey> {
        FirmwareKey::new(self.0)
    }
}
