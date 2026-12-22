//! `dk_ui_view_desc` of `<dk/platform/ui.h>`. Every call of a module callback goes through `ViewFirmware::run_as`: it runs as the owner of the view.

use crate::input_event::InputEvent;
use crate::open_error::OpenError;
use crate::view_firmware::ViewFirmware;
use core::ffi::c_void;
use core::mem::{offset_of, size_of};

/// `draw(arg, canvas)`: `canvas` is a `dk_canvas`, which the pool only passes on.
pub type DrawFn = unsafe extern "C" fn(*mut c_void, *const c_void);
/// `closed(arg)`.
pub type ClosedFn = unsafe extern "C" fn(*mut c_void);
/// `tick(arg)`: the page's own timer.
pub type TickFn = unsafe extern "C" fn(*mut c_void);
/// `dk_ui_view_input_fn`: `input(arg, event)`: 1 when a key is used.
pub type InputFn = unsafe extern "C" fn(*mut c_void, *const InputEvent) -> i32;

/// The `DK_UI_VIEW_OVERLAY` flag: the view is drawn over the stock screen and every key goes on.
const OVERLAY: u32 = dkrt_sdk::input::UI_VIEW_OVERLAY;
/// The longest period of `tick_ms`, as of `dk_ui_tick`: a longer one is cut.
const TICK_MAX_MS: u32 = 1_000_000;
/// The fastest clock `tick_units` counts: `TICK_MAX_MS` of it still fits 32 bits.
const PER_S_MAX: u32 = 4_000;

/// The desc of a module's view, a copy: the same layout as the C struct. A copy of it is safe to hold over a call (it is plain data); the callbacks, `id` and `arg` are the module's, valid for the life of its view.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ViewDesc {
    size: u32,
    id: *const u8,
    flags: u32,
    draw: Option<DrawFn>,
    input: Option<InputFn>,
    closed: Option<ClosedFn>,
    arg: *mut c_void,
    tick: Option<TickFn>,
    tick_ms: u32,
}

#[cfg(test)]
mod tests;

impl ViewDesc {
    /// The field offsets in the order of the C struct, for the layout test.
    pub const OFFSETS: [usize; 9] = [
        offset_of!(ViewDesc, size),
        offset_of!(ViewDesc, id),
        offset_of!(ViewDesc, flags),
        offset_of!(ViewDesc, draw),
        offset_of!(ViewDesc, input),
        offset_of!(ViewDesc, closed),
        offset_of!(ViewDesc, arg),
        offset_of!(ViewDesc, tick),
        offset_of!(ViewDesc, tick_ms),
    ];

    /// The size of the desc of version 1, the one this runtime knows: a module sets `size` to it.
    pub const SIZE: usize = size_of::<ViewDesc>();

    /// The smallest `size` a desc may have: the end of the last field of version 1 (`tick_ms`). It is not `SIZE`: a field appended later grows `SIZE` but must not make this runtime refuse the modules built before it, so this stays at the version 1 end.
    const SIZE_V1: usize = offset_of!(ViewDesc, tick_ms) + size_of::<u32>();

    /// No flags, no callback.
    pub const EMPTY: ViewDesc = ViewDesc {
        size: 0,
        id: core::ptr::null(),
        flags: 0,
        draw: None,
        input: None,
        closed: None,
        arg: core::ptr::null_mut(),
        tick: None,
        tick_ms: 0,
    };

    /// The desc a module's pointer names, read as far as its `size` says and no further. A null pointer, a `size` below the version 1 desc or above the one this runtime knows is refused; a field that `size` does not cover reads as absent.
    ///
    /// # Safety
    /// `ptr` is null or readable for the `size` bytes that its first word names.
    pub unsafe fn read(ptr: *const ViewDesc) -> Result<ViewDesc, OpenError> {
        if ptr.is_null() {
            return Err(OpenError::Desc);
        }
        // SAFETY: `size` is the first word of every version of the desc, and `ptr` is readable for it.
        let size = unsafe { ptr.cast::<u32>().read() } as usize;
        if !(Self::SIZE_V1..=Self::SIZE).contains(&size) {
            return Err(OpenError::Desc);
        }
        let mut desc = Self::EMPTY;
        // SAFETY: `size` bytes are readable at `ptr` and fit the struct, whose every field accepts any bit pattern; what is not copied stays as EMPTY (a field of a later version, which this one does not read).
        unsafe {
            core::ptr::copy_nonoverlapping(
                ptr.cast::<u8>(),
                core::ptr::addr_of_mut!(desc).cast::<u8>(),
                size,
            );
        }
        Ok(desc)
    }

    /// Whether the desc is acceptable to open: it has an `id` and `draw`, no flag but the overlay, and a period when it has a `tick`.
    pub(crate) fn check(&self) -> Result<(), OpenError> {
        let ok = !self.id.is_null()
            && self.draw.is_some()
            && self.flags & !OVERLAY == 0
            && (self.tick.is_none() || self.tick_ms > 0);
        if ok {
            Ok(())
        } else {
            Err(OpenError::Desc)
        }
    }

    /// Whether both descs name the same view: the same `id` text (both are checked, so neither is null).
    pub(crate) fn same_id(&self, other: &ViewDesc) -> bool {
        if self.id.is_null() || other.id.is_null() {
            return false;
        }
        let mut at = 0;
        loop {
            // SAFETY: the `id` of a desc is a NUL-terminated string in module memory, valid for the life of its view (`<dk/platform/ui.h>`); both are read up to the first byte that differs or NUL.
            let (a, b) = unsafe { (self.id.add(at).read(), other.id.add(at).read()) };
            if a != b {
                return false;
            }
            if a == 0 {
                return true;
            }
            at += 1;
        }
    }

    /// The hash of the `id` text (`dkheader::name_hash`): the name that an action's `scope` gives. 0 for a desc with no `id`.
    pub(crate) fn id_hash(&self) -> u32 {
        if self.id.is_null() {
            return 0;
        }
        let mut len = 0;
        // SAFETY: the `id` of a desc is a NUL-terminated string in module memory, valid for the life of its view (`<dk/platform/ui.h>`); it is read up to the NUL.
        while unsafe { self.id.add(len).read() } != 0 {
            len += 1;
        }
        // SAFETY: the `len` bytes before the NUL were just read.
        dkheader::name_hash_bytes(unsafe { core::slice::from_raw_parts(self.id, len) })
    }

    pub const fn is_overlay(&self) -> bool {
        self.flags & OVERLAY != 0
    }

    pub const fn flags(&self) -> u32 {
        self.flags
    }

    pub(crate) const fn has_input(&self) -> bool {
        self.input.is_some()
    }

    pub(crate) const fn has_tick(&self) -> bool {
        self.tick.is_some()
    }

    /// The period of `tick` in clock units, when `per_s` units make a second: rounded up to whole units and at least one (as `dk_ui_tick`).
    pub(crate) fn tick_units(&self, per_s: u32) -> u32 {
        // 32-bit only: the ColdFire has no 64-bit multiply, which an overflow check (`saturating_mul`) would need. 1,000,000 ms of a clock of at most 4,000 units a second fit, so a faster clock is counted as that one. A plain division: `div_ceil` also asks for the remainder, in a form that the ColdFire lacks.
        (self
            .tick_ms
            .min(TICK_MAX_MS)
            .wrapping_mul(per_s.min(PER_S_MAX))
            .wrapping_add(999)
            / 1000)
            .max(1)
    }

    /// The desc without its callbacks, `id` and argument; the flags stay, as they say how the firmware view treats keys until it is gone.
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

    pub(crate) fn call_closed(&self, fw: &ViewFirmware, owner: usize) {
        if let Some(closed) = self.closed {
            // SAFETY: as `call_draw`.
            fw.run_as(owner, || unsafe { closed(self.arg) });
        }
    }

    pub(crate) fn call_tick(&self, fw: &ViewFirmware, owner: usize) {
        if let Some(tick) = self.tick {
            // SAFETY: as `call_draw`.
            fw.run_as(owner, || unsafe { tick(self.arg) });
        }
    }

    /// The module's `input` with `event`, or 0 (not used) when it has none.
    pub(crate) fn call_input(&self, fw: &ViewFirmware, owner: usize, event: &InputEvent) -> i32 {
        match self.input {
            // SAFETY: as `call_draw`; `event` is valid for the call.
            Some(input) => fw.run_as(owner, || unsafe { input(self.arg, event) }),
            None => 0,
        }
    }
}
