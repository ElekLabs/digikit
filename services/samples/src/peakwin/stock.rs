//! The stock-slot window: min/max columns of the sample a track's own sample slot selects (knob D of the stock SRC page), for a module page
//! that draws it (`dk_sample_stock_peaks_window`). The PCM of a stock slot is in the DSP's memory, so the adapter reads the slot's file from
//! the card by the id in its key (`dkpool_window_step` with a null path). One window for all modules: only one page is drawn at a time.
//! Its key is the slot, the token `dkpool_describe_slot` gives the load and the frame range; a new key replaces a pending one as in a
//! client's window.
use super::{check_args, lookup, start, Key, Link, PeakJob, PeakJobs, PeakWindows, State, Window, REQ0, WINDOW0};
use crate::pool::{Pool, WindowStepFn};
use dkrt_abi::core_api::{CoreApi, JOB_E_CANCELLED};
use dkrt_sdk::api::JobDoneFn;
use dkrt_sdk::sample_tracks::Handle;
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND, E_RANGE};

/// The client number the stock window's job carries (no client has it).
pub(super) const STOCK_CLIENT: usize = 0x7fff_ffff;

pub(super) const STOCK_WINDOW0: Window = Window {
    client: STOCK_CLIENT,
    ..WINDOW0
};

const HANDLE0: Handle = REQ0.handle;

/// The handle of the sample `track`'s own slot selects, or an error (`E_NOT_FOUND`: no kit, an empty, free or reset slot).
///
/// # Safety
/// The adapter's calls.
pub(crate) unsafe fn stock_handle(pool: &Pool, track: u32) -> Result<Handle, i32> {
    if track >= 16 {
        return Err(E_CONTRACT);
    }
    if !pool.stock_present() {
        return Err(E_CONTRACT);
    }
    let raw = pool.track_slot(track);
    if raw < 0 {
        return Err(E_NOT_FOUND);
    }
    let slot = crate::stock::slot_of(raw as u32);
    if slot == 0 {
        return Err(E_NOT_FOUND);
    }
    let mut h = HANDLE0;
    let rc = pool.describe_slot(slot, &mut h);
    if rc != 0 || h.token == 0 || h.frames == 0 {
        return Err(if rc < 0 { rc } else { E_NOT_FOUND });
    }
    Ok(h)
}

impl PeakWindows {
    /// `dk_sample_stock_peaks_window`, UI task: the columns when ready (copied to `out`), 0 while pending, or an error.
    ///
    /// # Safety
    /// `out` is null or writable for `capacity` bytes; the adapter's calls.
    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn stock_window<C: CoreApi>(
        &mut self,
        core: &C,
        jobs: &PeakJobs,
        done: JobDoneFn,
        pool: &Pool,
        track: u32,
        token: u32,
        first: u32,
        frames: u32,
        columns: u32,
        out: *mut u8,
        capacity: u32,
    ) -> i32 {
        if let Err(e) = check_args(out, frames, columns, capacity) {
            return e;
        }
        let hook = match pool.window_step() {
            Some(h) => h,
            None => return E_CONTRACT,
        };
        let h = match stock_handle(pool, track) {
            Ok(h) => h,
            Err(e) => return e,
        };
        if h.token != token {
            return E_NOT_FOUND;
        }
        if first as u64 + frames as u64 > h.frames as u64 {
            return E_RANGE;
        }
        let mut req = REQ0;
        req.key = Key {
            index: h.id,
            token,
            first,
            frames,
            columns,
        };
        req.handle = h;
        self.stock.client = STOCK_CLIENT;
        lookup(core, &jobs.stock, &mut self.stock, &req, Link { hook, done }, out)
    }

    /// The end of the stock window's job (`finish`): start the newer request, or take the result.
    pub(super) fn finish_stock<C: CoreApi>(
        &mut self,
        core: &C,
        cell: &PeakJob,
        status: i32,
        hook: Option<WindowStepFn>,
        done: Option<JobDoneFn>,
    ) {
        let w = &mut self.stock;
        if w.state != State::Pending {
            return;
        }
        if w.has_next {
            w.has_next = false;
            let req = w.next;
            match (hook, done) {
                (Some(hook), Some(done)) => {
                    start(core, cell, w, &req, Link { hook, done });
                }
                _ => w.state = State::Idle,
            }
            return;
        }
        w.state = if status == 0 {
            State::Ready
        } else if status == JOB_E_CANCELLED {
            State::Idle
        } else {
            State::Failed(status)
        };
    }
}

#[cfg(test)]
mod tests;
