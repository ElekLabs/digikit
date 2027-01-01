//! One step of a peak window (`dkpool_window_step` of dkrt_pool.h), on the worker task: the store file of the block is read again, and its
//! frames are folded into the window's columns.
use super::chunks::SECTOR;
use super::loaded::LoadedFiles;
use crate::extrema::Fold;
use core::ffi::CStr;
use dkrt_abi::store_reader::{Run, StoreReader, RUN_SECTORS};
use dkrt_sdk::sample::HEADER_BYTES;
use dkrt_sdk::sample_tracks::Handle;
use dkrt_sdk::{E_CHANGED, E_CONTRACT, E_FORMAT, E_LOST, E_NOMEM, E_NOT_FOUND, E_POOL, E_READ};

/// Most bytes of PCM one step reads (`DKPOOL_WINDOW_CHUNK`).
const STEP_BYTES: u32 = 65536;

/// What a window folds: `out.len()` columns of the frames `[first, first + frames)`, read up to `cursor`.
pub struct Window<'a> {
    pub first: u32,
    pub frames: u32,
    pub out: &'a mut [[i16; 2]],
    pub cursor: &'a mut u32,
}

/// 1: call again; 0: done; else a negative code. The step leases `path` for the length of its reads and compares its content with what
/// the block was loaded from: a replaced file is not drawn, a copy of the same file is. The caller answers for the handle being current.
pub fn window_step(
    files: &StoreReader,
    loaded: &LoadedFiles,
    handle: &Handle,
    path: &CStr,
    window: Window<'_>,
    run: &mut Run,
) -> i32 {
    let Some(block) = loaded.get(handle.id) else {
        return E_LOST;
    };
    let Window {
        first,
        frames,
        out,
        cursor,
    } = window;
    let columns = out.len() as u32;
    let inside = columns != 0
        && frames != 0
        && first <= block.frames
        && frames <= block.frames - first
        && (first..=first + frames).contains(cursor);
    if !inside {
        return E_CONTRACT;
    }
    let stride = 2 * block.channels;
    let mut at = *cursor;
    let end = (first + frames).min(at + STEP_BYTES / stride);
    let size = block.size as usize;
    if size < HEADER_BYTES || ((size - HEADER_BYTES) / (stride as usize)) < end as usize {
        return E_FORMAT;
    }
    let lease = match files.lease(path) {
        Ok(lease) => lease,
        Err(E_NOT_FOUND) => return E_CHANGED,
        Err(E_NOMEM) => return E_POOL,
        Err(_) => return E_READ,
    };
    if lease.size() != block.size || lease.hash() != block.hash {
        return E_CHANGED;
    }
    let Some(mut fold) = Fold::new(first, frames, columns, at.min(first + frames - 1)) else {
        return E_CONTRACT;
    };
    let total = size.div_ceil(SECTOR);
    while at < end {
        let byte = HEADER_BYTES + (at * stride) as usize;
        let (sector, skip) = (byte / SECTOR, byte % SECTOR);
        let count = (total - sector).min(RUN_SECTORS);
        if lease.read_run(sector as u32, count, run).is_err() {
            return E_READ;
        }
        let n = (((count * SECTOR - skip) / stride as usize) as u32).min(end - at);
        fold.feed(
            out,
            &run.bytes()[skip..skip + (n * stride) as usize],
            block.channels as usize,
        );
        at += n;
    }
    *cursor = at;
    i32::from(at < first + frames)
}
