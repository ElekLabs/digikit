//! One step of a peak window read from the card file of an entry (the worker task of `peakwin.rs`; `dkpool_window_step` is the same step for the SHARC backing). The step makes
//! no store call and touches no state of the owner: it leases the file by its path, reads the PCM of the window from the cursor on, folds it into the columns (`extrema.rs`) and
//! lets the lease go.
//!
//! Tasks: `dkrt_store_lease`, `dkrt_store_read` and `dkrt_store_unlease` take the store lock themselves and use no staging buffer (`runtime/core/src/rs/src/storage/store.rs`: "any
//! task"; the DN2 adapter's `dkpool_window_step` does the same in this task), so the job task may use them while the UI task loads or recounts another file through its own lease. The step
//! owns its lease and its sector buffer; nothing is shared with the owner.
//!
//! The lease is taken for each step, not for the whole window: a window that is cancelled or abandoned leaves nothing behind, and a file that was replaced since the load is found
//! before any PCM of it is counted (`E_CHANGED`: the file's content hash is not the one the entry was loaded from, or the path no longer names a file). The PCM is read in runs of
//! `RUN_SECTORS` sectors, one card transaction each; the store lock is held for one run at a time, so a load or the UI is never made to wait for more than a run.
//!
//! The same step counts an overview: its columns are of `width` frames (`Cut::width`), not equal parts of the window, and the cut is the whole entry.

use crate::extrema::Fold;
use core::ffi::CStr;
use dkrt_abi::store_reader::{Run, Sector, StoreReader, RUN_SECTORS};
use dkrt_sdk::sample::{native_header, HEADER_BYTES};
use dkrt_sdk::{E_BUSY, E_CHANGED, E_CONTRACT, E_FORMAT, E_NOT_FOUND, E_RANGE};

const SECTOR: usize = 512;

/// Most bytes of PCM one step reads: as `DKPOOL_WINDOW_CHUNK` of the adapter, so a step stays short for the job task (128 sectors).
pub(crate) const STEP_BYTES: usize = 65536;

/// What a step counts: the frames `[first, first + frames)` of an entry into `columns` columns. `width` 0: the columns are equal parts of the window; else each is `width` frames
/// (an overview). `stamp` is the content hash of the file the entry was loaded from.
#[derive(Clone, Copy)]
pub(crate) struct Cut {
    pub(crate) first: u32,
    pub(crate) frames: u32,
    pub(crate) columns: u32,
    pub(crate) width: u32,
    pub(crate) stamp: u32,
}

/// Fold the next piece of the cut of the entry (`entry_frames` long) into `out` (one `[min, max]` for each column, zeroed by the caller before the first step) from frame `*cursor`
/// on, and advance the cursor. `Ok(true)`: more to do; `Ok(false)`: the cut is complete. A store that is busy with a load or a read of the UI task is not a failure: the step ends
/// at once with `Ok(true)` and the next one tries again. A failed step leaves `out` part counted: the job ends with the error and nothing of `out` is used.
pub(crate) fn step(
    reader: &StoreReader,
    path: &CStr,
    entry_frames: u32,
    cut: Cut,
    out: &mut [[i16; 2]],
    cursor: &mut u32,
    run: &mut Run,
) -> Result<bool, i32> {
    match counted(reader, path, entry_frames, cut, out, cursor, run) {
        Err(E_BUSY) => Ok(true),
        other => other,
    }
}

fn counted(
    reader: &StoreReader,
    path: &CStr,
    entry_frames: u32,
    cut: Cut,
    out: &mut [[i16; 2]],
    cursor: &mut u32,
    run: &mut Run,
) -> Result<bool, i32> {
    let Cut {
        first,
        frames,
        columns,
        width,
        stamp,
    } = cut;
    if out.is_empty() || frames == 0 || *cursor < first || *cursor - first > frames {
        return Err(E_CONTRACT);
    }
    if first as u64 + frames as u64 > entry_frames as u64 {
        return Err(E_RANGE);
    }
    let file = reader.lease(path).map_err(|e| match e {
        E_NOT_FOUND => E_CHANGED,
        other => other,
    })?;
    if file.hash() != stamp {
        return Err(E_CHANGED);
    }
    let mut head = Sector::zeroed();
    file.read(0, &mut head)?;
    let (file_frames, channels) = native_header(head.bytes(), file.size())?;
    if file_frames != entry_frames {
        return Err(E_CHANGED);
    }
    if channels != 1 && channels != 2 {
        return Err(E_FORMAT);
    }
    let stride = 2 * channels as usize;
    let end = (first + frames).min(*cursor + (STEP_BYTES / stride) as u32);
    let mut at = *cursor;
    let fold = if width == 0 {
        Fold::new(first, frames, columns, at)
    } else {
        Fold::by_width(first, frames, width, at)
    };
    let Some(mut fold) = fold else {
        return Err(E_CONTRACT);
    };
    while at < end {
        // a frame never crosses a sector: the header is 64 bytes and a frame 2 or 4, so the run holds whole frames
        let byte = HEADER_BYTES + at as usize * stride;
        let (index, skip) = (byte / SECTOR, byte % SECTOR);
        let sectors = (skip + (end - at) as usize * stride)
            .div_ceil(SECTOR)
            .min(RUN_SECTORS);
        file.read_run(index as u32, sectors, run)?;
        let n = ((sectors * SECTOR - skip) / stride).min((end - at) as usize);
        if n == 0 {
            return Err(E_FORMAT);
        }
        fold.feed(
            out,
            &run.bytes()[skip..skip + n * stride],
            channels as usize,
        );
        at += n as u32;
    }
    *cursor = at;
    Ok(at < first + frames)
}

#[cfg(test)]
mod tests;
