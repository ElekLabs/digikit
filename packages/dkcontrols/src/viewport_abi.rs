//! The C calls of the SDK over [`SampleViewport`]: `dk_sample_viewport_sync`, `dk_sample_viewport_zoom` and `dk_sample_viewport_frame` of `<dk/ui/controls/sample_viewport.h>`. The runtime's import table
//! points at these functions (`runtime/core/src/rs/src/package/viewport.rs` checks their types against `sdk/decl`); a host test of C code exports them under the import names.
//! The pointers are the C `void *` (`*mut u8`, as `sdk/decl` types them). Pure: no allocation, no callback, no state but the caller's `SampleViewport`.
use crate::{SampleViewport, ViewportReading};

/// The input record of `dk_sample_viewport_sync` (`dk_sample_viewport_in`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewportInput {
    /// The sample length in frames (0 for none).
    pub frames: u32,
    /// The plot width in columns.
    pub width: u32,
    /// The START marker in frames.
    pub start: u32,
    /// The END marker in frames.
    pub end: u32,
    /// Nonzero when the page was just entered.
    pub entering: u32,
}

// The headers `<dk/ui/controls/sample_viewport.h>` and `<dk/sample/frame_window.h>` assert the same sizes.
const _: () = assert!(core::mem::size_of::<SampleViewport>() == 28);
const _: () = assert!(core::mem::size_of::<ViewportInput>() == 20);
const _: () = assert!(core::mem::size_of::<crate::FrameWindow>() == 12);
const _: () = assert!(core::mem::size_of::<ViewportReading>() == 24);

/// `dk_sample_viewport_sync(vp, in, out)`: enters or syncs, then writes the view to `out`. A null pointer does nothing.
///
/// # Safety
/// `vp` points to a `SampleViewport` (4-byte aligned), `input` to a `ViewportInput` and `out` to room for a `ViewportReading`.
pub unsafe extern "C" fn sync(vp: *mut u8, input: *const u8, out: *mut u8) {
    if vp.is_null() || input.is_null() || out.is_null() {
        return;
    }
    let (vp, i) = (
        &mut *(vp as *mut SampleViewport),
        &*(input as *const ViewportInput),
    );
    let out = out as *mut ViewportReading;
    vp.take(i.entering != 0, i.frames, i.width, i.start, i.end);
    *out = vp.reading();
}

/// `dk_sample_viewport_zoom(vp, delta)`.
///
/// # Safety
/// `vp` points to a `SampleViewport` (4-byte aligned).
pub unsafe extern "C" fn zoom(vp: *mut u8, delta: i32) {
    if !vp.is_null() {
        (*(vp as *mut SampleViewport)).zoom(delta);
    }
}

/// `dk_sample_viewport_frame(frames, word)`.
pub extern "C" fn frame(frames: u32, word: u32) -> u32 {
    SampleViewport::frame_of_word(frames, word)
}

#[cfg(test)]
mod tests;
