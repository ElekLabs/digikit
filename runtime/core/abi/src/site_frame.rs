//! `SiteFrame` and `Action`: the typed view of what the core site relay hands a service's hook (docs/plans/site-relay.md, "Prototype, as built"). Generic: it knows no site.
//!
//! The relay stub saves the site's registers in a frame and calls the hook as `extern "C" fn(frame: *mut u32, arg: u32) -> u32`. Word by word the frame is `d0..d7` (words 0 to 7), `a0..a6`
//! (8 to 14), the condition codes (15) and the `target` of a Retarget (16); word 17 is the stub's own slot and the site's stack starts at byte 72 (word 18). At a function-entry site that stack holds the return address
//! first and the function's arguments after it. At a call site there is no return address: the site's stack starts with the arguments the code pushed for the call.
//!
//! The view is a base pointer, not a reference to a struct: a struct could not give the stack words behind it without leaving its own bounds.

/// The layout of the frame in bytes, as `runtime/core/src/cf/relay.s` builds it (`FRAME_D`, `FRAME_A0`, `FRAME_CCR`, `FRAME_BYTES` and `SITE_STACK` there; a host test of the core
/// compares them): `d0..d7` from byte 0, `a0..a6` from 32, the condition codes at 60, the target of a Retarget at 64, the saved words end at 68 (the stub's slot follows) and the site's
/// stack starts at 72.
pub const FRAME_D: usize = 0;
pub const FRAME_A0: usize = 32;
pub const FRAME_CCR: usize = 60;
pub const FRAME_TARGET: usize = 64;
pub const FRAME_BYTES: usize = 68;
pub const SITE_STACK: usize = 72;

/// The same offsets as words of the frame.
const D0: usize = FRAME_D / 4;
const A0: usize = FRAME_A0 / 4;
const CCR: usize = FRAME_CCR / 4;
const TARGET: usize = FRAME_TARGET / 4;
/// The first word of the site's stack.
const STACK: usize = SITE_STACK / 4;

/// A data register of the frame (`d0..d7`): the discriminant is its word, so no index can leave the frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum DReg {
    D0,
    D1,
    D2,
    D3,
    D4,
    D5,
    D6,
    D7,
}

/// An address register of the frame (`a0..a6`; `a7` is the stack pointer, not saved as a register): the discriminant is its index from `a0`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum AReg {
    A0,
    A1,
    A2,
    A3,
    A4,
    A5,
    A6,
}

/// What the relay does when the hook returns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Run the displaced instructions (the site's tail), then the site.
    Continue,
    /// Restore the registers, with `d0` set to the value, and return to the site's caller. Valid only at a function-entry site.
    Return(u32),
    /// The service did the work of the site's first instruction, a call: restore the registers with `d0` set to the value and go on at the site's resume address, as if the call had
    /// returned. Valid only at a site whose hook `consumes` (the port declaration); at any other relay site the resume address is the start of the tail, so the displaced instructions run
    /// with `d0` changed.
    Consumed(u32),
    /// Go on at this address instead of the site's tail: the registers and condition codes are restored (with `d0` as the hook left it) and the firmware continues there, as `Consumed` continues at
    /// the resume address. The hook's address is written to the frame's `target` word.
    Retarget(u32),
}

/// The relay's word for [`Action::Continue`] (the hook's `d0`).
pub const CONTINUE: u32 = 0;
/// The relay's word for [`Action::Return`].
pub const RETURN: u32 = 1;
/// The relay's word for [`Action::Consumed`].
pub const CONSUMED: u32 = 2;
/// The relay's word for [`Action::Retarget`].
pub const RETARGET: u32 = 3;

/// The register frame of one relayed site call.
pub struct SiteFrame {
    base: *mut u32,
}

impl SiteFrame {
    /// The view of the frame at `base`.
    ///
    /// # Safety
    /// `base` is the frame of a live relay call (or, in a test, a buffer of at least [`SiteFrame::words`] words). It stays valid for the life of the view, and `stack_word(n)` reads only
    /// where the site's stack has a word `n`.
    pub unsafe fn from_raw(base: *mut u32) -> SiteFrame {
        SiteFrame { base }
    }

    /// The words of a frame: registers, condition codes, the target, the stub's slot and the first word of the site's stack.
    pub const fn words() -> usize {
        STACK + 1
    }

    /// Data register `r` as the site had it.
    pub fn d(&self, r: DReg) -> u32 {
        // SAFETY: `from_raw` makes the frame valid, and a `DReg` is one of its first 8 words
        unsafe { self.base.add(D0 + r as usize).read() }
    }

    /// Address register `r` as the site had it.
    pub fn a(&self, r: AReg) -> u32 {
        // SAFETY: as `d`: an `AReg` is one of the 7 words from `A0`
        unsafe { self.base.add(A0 + r as usize).read() }
    }

    /// The condition codes (the low byte) the relay restores.
    pub fn ccr(&self) -> u32 {
        // SAFETY: as `d`
        unsafe { self.base.add(CCR).read() }
    }

    /// End the hook with `action`: a `Return` or `Consumed` writes its value to the frame's `d0` (what the relay leaves for the site's caller or for the code at the resume address), a
    /// `Retarget` writes its address to the frame's `target`, then the word the relay reads from the hook's `d0` is given back (`Continue` writes nothing, so the stock code sees every register
    /// as it was).
    pub fn finish(&mut self, action: Action) -> u32 {
        match action {
            Action::Continue => CONTINUE,
            Action::Return(d0) => {
                // SAFETY: as `d`
                unsafe { self.base.add(D0).write(d0) };
                RETURN
            }
            Action::Consumed(d0) => {
                // SAFETY: as `d`
                unsafe { self.base.add(D0).write(d0) };
                CONSUMED
            }
            Action::Retarget(target) => {
                // SAFETY: as `d`; `TARGET` is the word after the condition codes
                unsafe { self.base.add(TARGET).write(target) };
                RETARGET
            }
        }
    }

    /// Word `n` of the site's stack (`n` 0 is the word at the stack pointer the site had). Raw: the site's owner knows what the code pushed (a call site has the arguments from word 0; a
    /// function-entry site has the return address there and the arguments from word 1).
    pub fn stack_word(&self, n: usize) -> u32 {
        // SAFETY: the caller of `from_raw` promised a word `n` on the site's stack
        unsafe { self.base.add(STACK + n).read() }
    }
}

#[cfg(test)]
mod tests;
