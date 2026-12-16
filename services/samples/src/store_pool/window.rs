//! One step of a peak window read from the card file of an entry (the worker task of `peakwin.rs`; `dkpool_window_step` is the same step for the SHARC backing). The step makes
//! no store call and touches no state of the owner: it leases the file by its path, reads the PCM of the window from the cursor on, folds it into the columns (`extrema.rs`) and
//! lets the lease go.
//!
//! Tasks: `dkrt_store_lease`, `dkrt_store_read` and `dkrt_store_unlease` take the store lock themselves and use no staging buffer (`runtime/core/src/rs/src/storage/store.rs`: "any
//! task"; the DN2 adapter's `dkpool_window_step` does the same in this task), so the job task may use them while the UI task loads or recounts another file through its own lease. The step
//! owns its lease and its sector buffer; nothing is shared with the owner.
//!
//! The lease is taken for each step, not for the whole window: a window that is cancelled or abandoned leaves nothing behind, and a file that was replaced since the load is found
//! by its header before any PCM of it is counted (`E_CHANGED`: the frame count is not the entry's, or the path no longer names a file).

use crate::extrema::Fold;
use core::ffi::CStr;
use dkrt_abi::store_reader::{Sector, StoreReader};
use dkrt_sdk::sample::{native_header, HEADER_BYTES};
use dkrt_sdk::{E_CHANGED, E_CONTRACT, E_FORMAT, E_NOT_FOUND, E_RANGE};

const SECTOR: usize = 512;

/// Most bytes of PCM one step reads: as `DKPOOL_WINDOW_CHUNK` of the adapter, so a step stays short for the job task (128 sector reads).
pub(crate) const STEP_BYTES: usize = 65536;

/// Fold the next piece of the window `[first, first + frames)` of the entry (`entry_frames` long) into `out` (one `[min, max]` for each column, zeroed by the caller before the
/// first step) from frame `*cursor` on, and advance the cursor. `Ok(true)`: more to do; `Ok(false)`: the window is complete. A failed step leaves `out` part counted: the job
/// ends with the error and nothing of `out` is used.
pub(crate) fn step(
    reader: &StoreReader,
    path: &CStr,
    entry_frames: u32,
    first: u32,
    frames: u32,
    out: &mut [[i16; 2]],
    cursor: &mut u32,
) -> Result<bool, i32> {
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
    let mut sector = Sector::zeroed();
    file.read(0, &mut sector)?;
    let (file_frames, channels) = native_header(sector.bytes(), file.size())?;
    if file_frames != entry_frames {
        return Err(E_CHANGED);
    }
    let stride = 2 * channels as usize;
    let end = (first + frames).min(*cursor + (STEP_BYTES / stride) as u32);
    let mut at = *cursor;
    let Some(mut fold) = Fold::new(first, frames, out.len() as u32, at) else {
        return Err(E_CONTRACT);
    };
    while at < end {
        let byte = HEADER_BYTES + at as usize * stride;
        let (index, skip) = (byte / SECTOR, byte % SECTOR);
        file.read(index as u32, &mut sector)?;
        // a frame never crosses a sector: the header is 64 bytes and a frame 2 or 4
        let n = ((SECTOR - skip) / stride).min((end - at) as usize);
        if n == 0 {
            return Err(E_FORMAT);
        }
        fold.feed(
            out,
            &sector.bytes()[skip..skip + n * stride],
            channels as usize,
        );
        at += n as u32;
    }
    *cursor = at;
    Ok(at < first + frames)
}

#[cfg(test)]
mod tests;
