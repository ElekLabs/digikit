//! The stock-slot window: min/max columns of the sample a track's own sample slot selects (knob D of the
//! stock SRC page), for a module page that draws it (`dk_sample_stock_peaks_window`). The PCM of a stock
//! slot is in the DSP's memory, so the adapter reads the slot's file from the card by the id in its key
//! (`dkpool_window_step` with a null path). It is the owner's one window under a client of its own
//! (`STOCK_CLIENT`): only one page is drawn at a time, as for a client's window. Its key is the slot, the
//! token `dkpool_describe_slot` gives the load and the frame range; a new key replaces a pending one, as in
//! a client's window.
use super::peak_job::{Key, WindowRequest};
use super::PeakWindows;
use crate::pool::answer::Answer;
use crate::pool::window_source::WindowSource;
use crate::pool::Pool;
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::sample_tracks::{Handle, PATH};
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND, E_RANGE};

/// The client number the stock window's requests carry (no client has it).
pub(crate) const STOCK_CLIENT: u32 = 0x7fff_ffff;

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
    let mut h = Handle {
        id: 0,
        token: 0,
        base_l: 0,
        base_r: 0,
        frames: 0,
        rate: 0,
        channels: 0,
    };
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
        pool: &Pool,
        track: u32,
        token: u32,
        first: u32,
        frames: u32,
        columns: u32,
        out: *mut u8,
        capacity: u32,
    ) -> i32 {
        if columns < 1 || columns > 128 || frames < 1 {
            return E_CONTRACT;
        }
        let answer = Answer::new(out, capacity);
        if answer.holds_samples(columns as usize * 4).is_err() {
            return E_CONTRACT;
        }
        let source = match WindowSource::of_pool(pool) {
            Some(s) => s,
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
        let key = Key {
            client: STOCK_CLIENT,
            index: h.id,
            token,
            first,
            frames,
            columns,
            width: 0,
        };
        let req = WindowRequest {
            key,
            handle: h,
            path: [0; PATH + 1],
            stamp: 0,
        };
        // SAFETY: `out` holds the columns (`holds_samples`); the adapter's calls
        super::lookup(core, self.link, &mut self.win, &req, source, Some(answer))
    }
}

#[cfg(test)]
mod tests;