//! `StockTracks`: the stock-slot track table (docs/plans/stock-slot-tracks.md). Per track one `dk_sample_pool_entry` record and control set in
//! core/dsp-voice's DSP data (`_dv_strk_rec`, `_dv_strk_ctl`, found by name in `dyndsp_info`), holding the sample the track's own sample slot
//! (knob D of the stock SRC page) selects in the project's pool. A run-time machine reads it for its track with sample/pool.inc, as it reads a
//! pool entry; no module owns it and it takes no client slot.
//!
//! Each tick, every track: the adapter names the slot (`dkpool_track_slot`) and describes it (`dkpool_describe_slot`). When the slot or its
//! token changed, the published entry is closed, drained and the new one published through [`Writes`] (slot [`STOCK`]), exactly as a pool
//! entry. A slot that is free or reset describes as lost, so a stock reset closes the tracks as soon as the key array shows it.
//!
//! All-zero bytes are the initial state: nothing bound, every track idle with nothing published (the DSP table starts all zero, ready 0).
use crate::pool::Pool;
use crate::writes::{Writes, STOCK};
use dkrt_abi::core_api::{CoreApi, LOG_INFO};
use dkrt_sdk::logk;
use dkrt_abi::mem::iw;
use dkrt_sdk::sample_tracks::{Handle, Strack, FMT_PCM16, TRACKS};

const IDLE: u8 = 0;
const CLOSING: u8 = 1;
const PUBLISHING: u8 = 2;

/// What a track shows: the slot and the token of its sample (0, 0: nothing).
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    slot: u32,
    token: u32,
}
const NONE: Key = Key { slot: 0, token: 0 };

#[derive(Clone, Copy)]
struct Track {
    state: u8,
    /// What the DSP record holds once the state is IDLE (NONE: ready 0), or what a failed publish wanted (not retried until it changes).
    shown: Key,
    /// The key being published.
    want: Key,
}
const TRACK0: Track = Track {
    state: IDLE,
    shown: NONE,
    want: NONE,
};

pub(crate) struct StockTracks {
    /// 0: not looked up yet; 1: bound (the table's addresses are reserved in `Writes`); 2: no table in this image.
    bound: u8,
    tracks: [Track; TRACKS],
    /// What each track saw last (raw word, describe result), for the POOL_STOCK log.
    seen: [(i32, i32); TRACKS],
}

/// The name of the DSP address table of core/dyndsp and its import entries (runtime/platform/dyndsp/src/cf, the device objects): word 9 is the count,
/// then 32-byte entries of a 28-byte NUL padded name and the value (a DSP byte address for data).
const DYNDSP: &str = "dyndsp_info";
const DYNDSP_MAGIC: u32 = 0x4444_5350;
const W_COUNT: usize = 9;
const W_FIRST: usize = 10;
const ENTRY_WORDS: usize = 8;
const NAME_REC: &[u8] = b"_dv_strk_rec";
const NAME_CTL: &[u8] = b"_dv_strk_ctl";

impl StockTracks {
    pub(crate) const fn new() -> StockTracks {
        StockTracks {
            bound: 0,
            tracks: [TRACK0; TRACKS],
            seen: [(i32::MIN, 0); TRACKS],
        }
    }

    /// One step of every track, between two `Writes::pump` calls of the UI loop.
    ///
    /// # Safety
    /// The adapter's calls and the image's info table.
    pub(crate) unsafe fn step<C: CoreApi>(&mut self, core: &C, pool: &Pool, writes: &mut Writes) {
        if self.bound == 0 {
            let (present, rec, ctl) = (pool.stock_present(), find(core, NAME_REC), find(core, NAME_CTL));
            self.bound = match (present, rec, ctl) {
                (true, Some(rec), Some(ctl)) => {
                    writes.reserve(STOCK, rec, ctl);
                    // core/dsp-voice's data is in the DSP from boot: writes may go out at once
                    writes.ready(STOCK);
                    // the table is bss nobody zeroes: clear every track before the first publish (CLOSING waits for it)
                    let mut k = 0;
                    while k < TRACKS {
                        writes.clear(STOCK, k);
                        self.tracks[k].state = CLOSING;
                        k += 1;
                    }
                    1
                }
                _ => 2,
            };
            let why = if self.bound == 1 { 1 } else if !present { 2 } else { 3 };
            core.log(logk::POOL_STOCK, LOG_INFO, [0xff, why, rec.unwrap_or(0), ctl.unwrap_or(0), 0]);
        }
        if self.bound != 1 {
            return;
        }
        let mut k = 0;
        while k < TRACKS {
            let mut h = HANDLE0;
            let (key, raw, rc) = wanted(pool, k as u32, &mut h);
            if self.seen[k] != (raw, rc) {
                self.seen[k] = (raw, rc);
                let slot = if raw < 0 { 0 } else { slot_of(raw as u32) };
                core.log(logk::POOL_STOCK, LOG_INFO, [k as u32, raw as u32, slot, rc as u32, 0]);
            }
            let before = self.tracks[k].state;
            self.step_track(k, key, &h, writes);
            let after = self.tracks[k].state;
            if after != before {
                // a step of the publish (track | 0x100 | state << 12): 2 queued, 0 landed or given up (result: `published`), 1 closing
                let r = if after == IDLE { writes.published(STOCK, k) } else { 0 };
                core.log(
                    logk::POOL_STOCK,
                    LOG_INFO,
                    [k as u32 | 0x100 | (after as u32) << 12, h.frames, key.slot, r as u32, 0],
                );
            }
            k += 1;
        }
    }

    fn step_track(&mut self, k: usize, key: Key, h: &Handle, writes: &mut Writes) {
        let t = &mut self.tracks[k];
        if t.state == IDLE {
            if key == t.shown {
                return;
            }
            if t.shown != NONE {
                writes.close(STOCK, k);
                t.state = CLOSING;
            } else {
                publish(writes, k, key, h);
                t.want = key;
                t.state = PUBLISHING;
            }
        } else if t.state == CLOSING {
            if !writes.drained(STOCK, k) {
                return;
            }
            t.shown = NONE;
            t.state = IDLE;
            if key != NONE {
                publish(writes, k, key, h);
                t.want = key;
                t.state = PUBLISHING;
            }
        } else {
            let r = writes.published(STOCK, k);
            if r == 0 {
                return;
            }
            // a given-up publish leaves ready 0; `shown` keeps the key so it is not tried again until the slot changes
            t.shown = t.want;
            t.state = IDLE;
        }
    }
}

const HANDLE0: Handle = Handle {
    id: 0,
    token: 0,
    base_l: 0,
    base_r: 0,
    frames: 0,
    rate: 0,
    channels: 0,
};

/// The key the track should show, with its handle filled in; NONE for no sample (no kit yet, an empty slot, a free or reset slot).
/// Also the raw word and the describe result (for the log).
unsafe fn wanted(pool: &Pool, track: u32, h: &mut Handle) -> (Key, i32, i32) {
    let raw = pool.track_slot(track);
    if raw < 0 {
        return (NONE, raw, 0);
    }
    let slot = slot_of(raw as u32);
    if slot == 0 {
        return (NONE, raw, 0);
    }
    let rc = pool.describe_slot(slot, h);
    if rc != 0 || h.token == 0 {
        return (NONE, raw, rc);
    }
    (
        Key {
            slot,
            token: h.token,
        },
        raw,
        0,
    )
}

/// The stock slot id of a raw Sound word 28. [O] the encoding is read in the emulator (docs/plans/stock-slot-tracks.md); until then the word
/// is taken as the slot id itself (bank << 7 | index).
pub(crate) fn slot_of(raw: u32) -> u32 {
    raw & 0x3ff
}

fn publish(writes: &mut Writes, k: usize, key: Key, h: &Handle) {
    writes.publish(
        STOCK,
        k,
        &Strack {
            ready: 1,
            token: key.token,
            frames: h.frames,
            rate: h.rate,
            channels: h.channels,
            fmt: FMT_PCM16,
            base_l: h.base_l,
            base_r: if h.channels == 1 { h.base_l } else { h.base_r },
        },
    );
}

/// The DSP byte address of an import entry of `dyndsp_info`; None without the table or the entry.
unsafe fn find<C: CoreApi>(core: &C, name: &[u8]) -> Option<u32> {
    let t = core.info(dkheader::name_hash(DYNDSP));
    if t.is_null() {
        return None;
    }
    let w = |i: usize| iw(t, i);
    if w(0) != DYNDSP_MAGIC {
        return None;
    }
    let n = w(W_COUNT) as usize;
    let mut i = 0;
    while i < n {
        let e = t.add(W_FIRST + i * ENTRY_WORDS) as *const u8;
        let mut j = 0;
        let mut same = true;
        while j < 28 {
            let b = core::ptr::read_volatile(e.add(j));
            let want = if j < name.len() { name[j] } else { 0 };
            if b != want {
                same = false;
                break;
            }
            if b == 0 {
                break;
            }
            j += 1;
        }
        if same {
            return Some(w(W_FIRST + i * ENTRY_WORDS + 7));
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests;
