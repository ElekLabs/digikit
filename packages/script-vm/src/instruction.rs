//! One 32-bit instruction: op:8 a:8 b:8 c:8, or a signed 16 or 24-bit field.

#[derive(Clone, Copy)]
pub(crate) struct Instruction(pub(crate) u32);

impl Instruction {
    #[inline(always)]
    pub(crate) fn op(self) -> u8 {
        (self.0 >> 24) as u8
    }
    #[inline(always)]
    pub(crate) fn a(self) -> usize {
        ((self.0 >> 16) & 255) as usize
    }
    #[inline(always)]
    pub(crate) fn b(self) -> usize {
        ((self.0 >> 8) & 255) as usize
    }
    #[inline(always)]
    pub(crate) fn c(self) -> usize {
        (self.0 & 255) as usize
    }
    /// `c` as a signed byte.
    #[inline(always)]
    pub(crate) fn sc(self) -> i32 {
        self.0 as u8 as i8 as i32
    }
    /// `b` and `c` as an unsigned 16-bit value.
    #[inline(always)]
    pub(crate) fn bx(self) -> usize {
        (self.0 & 0xffff) as usize
    }
    /// `b` and `c` as a signed 16-bit value.
    #[inline(always)]
    pub(crate) fn sbx(self) -> isize {
        self.0 as u16 as i16 as isize
    }
    /// `a`, `b` and `c` as a signed 24-bit value.
    #[inline(always)]
    pub(crate) fn sbx24(self) -> isize {
        ((self.0 << 8) as i32 >> 8) as isize
    }
}
