//! The C calls of the SDK over [`SampleViewport`]: `dk_sample_viewport_init`, `_enter`, `_sync`, `_zoom` and `dk_frame_window_frame_of_word` of `<dk/ui/controls/sample_viewport.h>`. The runtime's
//! import table points at wrappers of these functions (`runtime/core/src/rs/src/package/viewport.rs` logs a refusal once and checks their types against `sdk/decl`); a host test of C code exports them
//! under the import names. The pointers are the C `void *` (`*mut u8`, as `sdk/decl` types them). No allocation, no callback, no state but the caller's `SampleViewport`.
//!
//! Every call but `init` checks the state's header first (`SampleViewport::check`) and answers `0`, or the negative cause of a [`ViewportFault`] and changes nothing: a null pointer, a state that was
//! never initialised, a state of a newer layout. `sync` then writes a zero reading, so a caller that ignores the status reads no stale view.
use crate::{SampleViewport, ViewportFault, ViewportReading};

/// The input record of `dk_sample_viewport_enter` and `dk_sample_viewport_sync` (`dk_sample_viewport_in`).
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
}

// The headers `<dk/ui/controls/sample_viewport.h>` and `<dk/sample/frame_window.h>` assert the same sizes.
const _: () = assert!(core::mem::size_of::<SampleViewport>() == 32);
const _: () = assert!(core::mem::size_of::<ViewportInput>() == 16);
const _: () = assert!(core::mem::size_of::<crate::FrameWindow>() == 12);
const _: () = assert!(core::mem::size_of::<ViewportReading>() == 24);

fn status(result: Result<(), ViewportFault>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(fault) => fault.status(),
    }
}

/// The state behind `vp` when it is a usable one.
///
/// # Safety
/// `vp` is null or points to 32 bytes the caller owns (4-byte aligned).
unsafe fn state<'a>(vp: *mut u8) -> Result<&'a mut SampleViewport, ViewportFault> {
    if vp.is_null() {
        return Err(ViewportFault::Null);
    }
    let state = &mut *(vp as *mut SampleViewport);
    state.check()?;
    Ok(state)
}

/// `dk_sample_viewport_init(vp)`: writes a fresh state (header size and version, nothing seen). Idempotent. `0`, or `-1` for a null pointer.
///
/// # Safety
/// `vp` is null or points to room for a `SampleViewport` (32 bytes, 4-byte aligned).
pub unsafe extern "C" fn init(vp: *mut u8) -> i32 {
    if vp.is_null() {
        return ViewportFault::Null.status();
    }
    *(vp as *mut SampleViewport) = SampleViewport::new();
    0
}

/// `dk_sample_viewport_enter(vp, in)`: the page is entered: takes the sample length, the width and the markers, START is the active marker and is brought into the view.
///
/// # Safety
/// `vp` points to a state, `input` to a `ViewportInput` (4-byte aligned); each may be null (refused).
pub unsafe extern "C" fn enter(vp: *mut u8, input: *const u8) -> i32 {
    if input.is_null() {
        return ViewportFault::Null.status();
    }
    let i = &*(input as *const ViewportInput);
    status(state(vp).map(|s| s.take(true, i.frames, i.width, i.start, i.end)))
}

/// `dk_sample_viewport_loop(vp, frame)`: takes the third marker (`SampleViewport::mark_loop`).
///
/// # Safety
/// `vp` points to a state or is null (refused).
pub unsafe extern "C" fn mark_loop(vp: *mut u8, frame: u32) -> i32 {
    status(state(vp).map(|s| s.mark_loop(frame)))
}

/// `dk_sample_viewport_sync(vp, in, out)`: takes the markers (the one that changed becomes the active one and the view follows it; the same input again changes nothing), then writes the view to `out`.
/// On a refusal `out` is written zero (when it is not null).
///
/// # Safety
/// `vp` points to a state, `input` to a `ViewportInput` and `out` to room for a `ViewportReading`; each may be null (refused).
pub unsafe extern "C" fn sync(vp: *mut u8, input: *const u8, out: *mut u8) -> i32 {
    let out = out as *mut ViewportReading;
    let done = if input.is_null() {
        Err(ViewportFault::Null)
    } else {
        let i = &*(input as *const ViewportInput);
        state(vp).map(|s| {
            s.take(false, i.frames, i.width, i.start, i.end);
            s.reading()
        })
    };
    if out.is_null() {
        return ViewportFault::Null.status();
    }
    match done {
        Ok(reading) => {
            *out = reading;
            0
        }
        Err(fault) => {
            *out = ViewportReading::default();
            fault.status()
        }
    }
}

/// `dk_sample_viewport_zoom(vp, delta)`. Before a sample was taken it does nothing (not a refusal).
///
/// # Safety
/// `vp` points to a state (4-byte aligned) or is null (refused).
pub unsafe extern "C" fn zoom(vp: *mut u8, delta: i32) -> i32 {
    status(state(vp).map(|s| s.zoom(delta)))
}

/// `dk_frame_window_frame_of_word(frames, word)`.
pub extern "C" fn frame_of_word(frames: u32, word: u32) -> u32 {
    SampleViewport::frame_of_word(frames, word)
}

#[cfg(test)]
mod tests;
