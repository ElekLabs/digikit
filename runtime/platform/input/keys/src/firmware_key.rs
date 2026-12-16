//! A key index the capture table has an entry for.

use crate::panel_code::PanelCode;

/// The entries of the capture table: one per firmware key index. The Syntakt's trig keys (24 to 39) and every key of the other devices are below it.
pub const KEYS: usize = 64;

/// A firmware key index below [`KEYS`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FirmwareKey(u8);

impl FirmwareKey {
    pub const fn new(index: u32) -> Option<Self> {
        if (index as usize) < KEYS {
            Some(Self(index as u8))
        } else {
            None
        }
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    pub const fn panel_code(self) -> PanelCode {
        PanelCode::new(self.0 as u32)
    }

    /// Every key of the table, in index order.
    pub fn each() -> impl Iterator<Item = FirmwareKey> {
        (0..KEYS as u8).map(FirmwareKey)
    }
}
