//! A key event of the firmware's walker.

use crate::key_flags::KeyFlags;
use crate::panel_code::PanelCode;
use core::ffi::c_void;

/// The `KeyEvent` of the firmware's walker: the key index at +0xc, the flags at +0x10.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyEvent {
    code: PanelCode,
    flags: KeyFlags,
}

const CODE_AT: usize = 0xc;
const FLAGS_AT: usize = 0x10;

impl KeyEvent {
    pub const fn new(code: PanelCode, flags: KeyFlags) -> Self {
        Self { code, flags }
    }

    /// The event the firmware's walker was called with.
    ///
    /// # Safety
    /// `event` points to a `KeyEvent` of the firmware: readable words at +0xc and +0x10.
    pub unsafe fn read(event: *const c_void) -> Self {
        let word = |at: usize| (event as *const u8).add(at).cast::<u32>().read_unaligned();
        Self::new(PanelCode::new(word(CODE_AT)), KeyFlags::new(word(FLAGS_AT)))
    }

    pub const fn code(self) -> PanelCode {
        self.code
    }

    pub const fn flags(self) -> KeyFlags {
        self.flags
    }
}
