//! `WindowSource`: what reads the frames of a peak window and folds them into columns, one step at a time, in the worker task. `peak_windows/` owns the rest of a window (the request,
//! the job, supersede, cancel and the result); a storage supplies only this step. Every storage has one: the step of a file storage (`dkpool_window_step`, of the stock pool or the
//! pool over sound memory, which reads the card file by its own record) or the card file read through the store reader (the SampleStore, which keeps the PCM in the peer's memory).
//! Both fold with the rule of `extrema.rs`, so the same file gives the same columns on every device.

use crate::pool::store_pool::{window_step, Cut, StorePool};
use crate::pool::WindowStepFn;
use core::ffi::CStr;
use dkrt_abi::store_reader::{Run, StoreReader};
use dkrt_sdk::sample_tracks::Handle;
use dkrt_sdk::E_CONTRACT;

#[derive(Clone, Copy)]
pub(crate) enum WindowSource {
    /// The step of a file storage.
    Step(WindowStepFn),
    /// The card file of the entry.
    File(StoreReader),
}

impl WindowSource {
    /// The card file of the entry, read through the store reader of the SampleStore storage.
    pub(crate) fn of_store(store: &StorePool) -> WindowSource {
        WindowSource::File(store.reader())
    }

    /// One step (worker task): 1 call again, 0 the window is complete, or a negative code. The arguments are those of `dkpool_window_step` (`dkrt_pool.h`) with the `cut` (the
    /// file storage takes its first three and columns of equal parts) and the `run` buffer of the file's reads; `out` holds `columns` pairs and `cursor` is the next frame to read.
    ///
    /// # Safety
    /// `handle` and `path` (NUL-terminated) are readable, `out` is writable for `columns` pairs and `cursor` for one word, `run` is writable, and nothing else touches them during the call.
    pub(crate) unsafe fn step(
        &self,
        handle: *const Handle,
        path: *const u8,
        cut: Cut,
        out: *mut i16,
        cursor: *mut u32,
        run: *mut Run,
    ) -> i32 {
        match self {
            WindowSource::Step(hook) => hook(
                handle,
                path,
                cut.first,
                cut.frames,
                cut.columns,
                out,
                cursor,
            ),
            WindowSource::File(reader) => {
                if handle.is_null()
                    || path.is_null()
                    || out.is_null()
                    || cursor.is_null()
                    || run.is_null()
                {
                    return E_CONTRACT;
                }
                let columns =
                    core::slice::from_raw_parts_mut(out.cast::<[i16; 2]>(), cut.columns as usize);
                match window_step(
                    reader,
                    CStr::from_ptr(path.cast()),
                    (*handle).frames,
                    cut,
                    columns,
                    &mut *cursor,
                    &mut *run,
                ) {
                    Ok(more) => i32::from(more),
                    Err(error) => error,
                }
            }
        }
    }
}
