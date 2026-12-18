//! `dk_ui_view_desc` of `<dk/platform/ui.h>`. Every call of a module callback goes through `ViewFirmware::run_as`: it runs as the owner of the view.

use crate::input_event::InputEvent;
use crate::view_firmware::ViewFirmware;
use core::ffi::c_void;

/// `draw(arg, canvas)`: `canvas` is a `dk_canvas`, which the pool only passes on.
pub type DrawFn = unsafe extern "C" fn(*mut c_void, *const c_void);
/// `key(arg, key, flags)`: 1 when the key is used.
pub type KeyFn = unsafe extern "C" fn(*mut c_void, u32, u32) -> i32;
/// `closed(arg)`.
pub type ClosedFn = unsafe extern "C" fn(*mut c_void);
/// `dk_ui_view_input_fn`: `input(arg, event)`.
pub type InputFn = unsafe extern "C" fn(*mut c_void, *const InputEvent) -> i32;

/// The `DK_UI_VIEW_OVERLAY` flag: the view is drawn over the stock screen and every key goes on.
const OVERLAY: u32 = dkrt_sdk::input::UI_VIEW_OVERLAY;

/// The desc of a module's view, a copy: the same layout as the C struct. A copy of it is safe to hold over a call (it is plain data); the callbacks are the module's, valid for the life of its view.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewDesc {
    flags: u32,
    draw: Option<DrawFn>,
    key: Option<KeyFn>,
    closed: Option<ClosedFn>,
    arg: *mut c_void,
}

impl ViewDesc {
    /// The field offsets in the order of the C struct, for the layout test.
    pub const OFFSETS: [usize; 5] = [
        core::mem::offset_of!(ViewDesc, flags),
        core::mem::offset_of!(ViewDesc, draw),
        core::mem::offset_of!(ViewDesc, key),
        core::mem::offset_of!(ViewDesc, closed),
        core::mem::offset_of!(ViewDesc, arg),
    ];

    /// No flags, no callback.
    pub const EMPTY: ViewDesc = ViewDesc {
        flags: 0,
        draw: None,
        key: None,
        closed: None,
        arg: core::ptr::null_mut(),
    };

    /// Whether the desc is acceptable to open: it has `draw` and no flag but the overlay.
    pub(crate) const fn is_valid(&self) -> bool {
        self.draw.is_some() && self.flags & !OVERLAY == 0
    }

    pub const fn is_overlay(&self) -> bool {
        self.flags & OVERLAY != 0
    }

    pub const fn flags(&self) -> u32 {
        self.flags
    }

    pub(crate) const fn has_draw(&self) -> bool {
        self.draw.is_some()
    }

    pub(crate) const fn has_key(&self) -> bool {
        self.key.is_some()
    }

    /// The desc without its callbacks and argument; the flags stay, as they say how the firmware view treats keys until it is gone.
    pub(crate) const fn without_callbacks(self) -> Self {
        Self {
            flags: self.flags,
            ..Self::EMPTY
        }
    }

    #[allow(
        clippy::not_unsafe_ptr_arg_deref,
        reason = "`canvas` is an opaque pointer that is only handed back to the module or to C, never dereferenced here"
    )]
    pub(crate) fn call_draw(&self, fw: &ViewFirmware, owner: usize, canvas: *const c_void) {
        if let Some(draw) = self.draw {
            // SAFETY: the module's draw callback and argument, accepted by `open` and valid until `closed` has run.
            fw.run_as(owner, || unsafe { draw(self.arg, canvas) });
        }
    }

    /// The module's `key`, or 0 when it has none.
    pub(crate) fn call_key(&self, fw: &ViewFirmware, owner: usize, key: u32, flags: u32) -> i32 {
        match self.key {
            // SAFETY: as `call_draw`.
            Some(f) => fw.run_as(owner, || unsafe { f(self.arg, key, flags) }),
            None => 0,
        }
    }

    pub(crate) fn call_closed(&self, fw: &ViewFirmware, owner: usize) {
        if let Some(closed) = self.closed {
            // SAFETY: as `call_draw`.
            fw.run_as(owner, || unsafe { closed(self.arg) });
        }
    }

    /// The module's `input` of this desc's argument.
    pub(crate) fn call_input(&self, fw: &ViewFirmware, owner: usize, input: InputFn, event: &InputEvent) -> i32 {
        // SAFETY: `input` was given by the module for its view (`ui_views_set_input`), with the argument of its desc.
        fw.run_as(owner, || unsafe { input(self.arg, event) })
    }
}
