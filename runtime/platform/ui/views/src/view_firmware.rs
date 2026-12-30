//! `ui_view_fw` of `view_pool.h`: what the pool asks of the firmware.

use core::ffi::c_void;
use dkrt_input_keys::{KeyFlags, ViewCookie};

/// The firmware side of the pool (`module_views.c` on the device, the fake of the host test): the same layout as the C struct, one table that lives as long as the pool. Every function takes `fw` back.
#[repr(C)]
pub struct ViewFirmware {
    fw: *mut c_void,
    poll_start: extern "C" fn(*mut c_void) -> i32,
    push: extern "C" fn(*mut c_void, u32, i32) -> u32,
    close: extern "C" fn(*mut c_void, u32),
    invalidate: extern "C" fn(*mut c_void, u32),
    emit: extern "C" fn(*mut c_void, u32, u32, usize, u32, u32),
    key_new_down: extern "C" fn(*mut c_void, u32, u32) -> i32,
    key_claim: extern "C" fn(*mut c_void, u32, u32),
    key_unwind: extern "C" fn(*mut c_void, u32, i32),
    key_down: extern "C" fn(*mut c_void, u32) -> i32,
    enter: extern "C" fn(*mut c_void, usize) -> u32,
    leave: extern "C" fn(*mut c_void, u32),
    top_view: extern "C" fn(*mut c_void) -> u32,
}

impl ViewFirmware {
    /// The field offsets in the order of the C struct, for the layout test.
    pub const OFFSETS: [usize; 13] = [
        core::mem::offset_of!(ViewFirmware, fw),
        core::mem::offset_of!(ViewFirmware, poll_start),
        core::mem::offset_of!(ViewFirmware, push),
        core::mem::offset_of!(ViewFirmware, close),
        core::mem::offset_of!(ViewFirmware, invalidate),
        core::mem::offset_of!(ViewFirmware, emit),
        core::mem::offset_of!(ViewFirmware, key_new_down),
        core::mem::offset_of!(ViewFirmware, key_claim),
        core::mem::offset_of!(ViewFirmware, key_unwind),
        core::mem::offset_of!(ViewFirmware, key_down),
        core::mem::offset_of!(ViewFirmware, enter),
        core::mem::offset_of!(ViewFirmware, leave),
        core::mem::offset_of!(ViewFirmware, top_view),
    ];

    /// Makes sure the per-pass poll runs: 0, or a negative code (the view is then not opened).
    pub(crate) fn poll_start(&self) -> i32 {
        (self.poll_start)(self.fw)
    }

    /// Makes the firmware view of slot `slot` and pushes it on the view stack: the view as an opaque word, 0 when it could not be made.
    pub(crate) fn push(&self, slot: u32, overlay: bool) -> u32 {
        (self.push)(self.fw, slot, i32::from(overlay))
    }

    /// Flags the view for removal; the firmware reports it with `ui_views_gone` later.
    pub(crate) fn close(&self, view: u32) {
        (self.close)(self.fw, view);
    }

    /// Asks for a redraw of the view.
    pub(crate) fn invalidate(&self, view: u32) {
        (self.invalidate)(self.fw, view);
    }

    /// A log event with its flags, the owner handle and two words.
    pub(crate) fn emit(&self, kind: u32, flags: u32, owner: usize, a: u32, b: u32) {
        (self.emit)(self.fw, kind, flags, owner, a, b);
    }

    /// Whether the event being walked is a press that nobody has taken (core/input).
    pub(crate) fn key_new_down(&self, code: u32, flags: KeyFlags) -> bool {
        (self.key_new_down)(self.fw, code, flags.raw()) != 0
    }

    /// The view of `cookie` took the new down `code`.
    pub(crate) fn key_claim(&self, code: u32, cookie: ViewCookie) {
        (self.key_claim)(self.fw, code, cookie.raw());
    }

    /// The view of `cookie` lost its keys: with `call` core/input delivers a synthetic up of each, without it only forgets them.
    pub(crate) fn key_unwind(&self, cookie: ViewCookie, call: bool) {
        (self.key_unwind)(self.fw, cookie.raw(), i32::from(call));
    }

    /// Runs `code` as the module `owner` (the owner key of the view): the runtime names it the running source, and what ran before is back after the call. Calls nest.
    pub(crate) fn run_as<R>(&self, owner: usize, code: impl FnOnce() -> R) -> R {
        let token = (self.enter)(self.fw, owner);
        let result = code();
        (self.leave)(self.fw, token);
        result
    }

    /// The view on top of the firmware's view stack, as the opaque word `push` gave; 0 when the stack is empty or cannot be read now.
    pub(crate) fn top_view(&self) -> u32 {
        (self.top_view)(self.fw)
    }

    /// Whether the logical key `key` is down now (a question to core/input's capture table, not state of the pool).
    pub(crate) fn key_down(&self, key: u32) -> bool {
        (self.key_down)(self.fw, key) != 0
    }
}
