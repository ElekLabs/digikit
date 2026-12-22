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

    /// The event as a firmware-shaped `KeyEvent` that a subscriber can read: its code at `CODE_AT` and its flags at `FLAGS_AT`, the rest zero. The one layout is those two offsets, the
    /// ones [`read`](Self::read) reads.
    pub const fn image(self) -> EventImage {
        let mut words = [0u32; IMAGE_WORDS];
        words[CODE_AT / 4] = self.code.raw();
        words[FLAGS_AT / 4] = self.flags.raw();
        EventImage(words)
    }

    pub const fn code(self) -> PanelCode {
        self.code
    }

    pub const fn flags(self) -> KeyFlags {
        self.flags
    }
}

const IMAGE_WORDS: usize = FLAGS_AT / 4 + 1;

/// The words of a `KeyEvent` up to its flags, as [`KeyEvent::image`] builds them. Not the firmware's object: the rest of it is zero.
#[repr(transparent)]
pub struct EventImage([u32; IMAGE_WORDS]);
