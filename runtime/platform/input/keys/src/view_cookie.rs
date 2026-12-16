//! The cookie of a module view.

const WORD_MASK: u32 = 0x00ff_ffff;

/// The 24-bit word core/ui gives for a view that takes a key. Its layout is core/ui's (`view_cookie.h` there); core/input keeps it whole and hands it back to the route function.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ViewCookie(u32);

impl ViewCookie {
    /// The cookie of a word; the bits above the 24th are dropped.
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw & WORD_MASK)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}
