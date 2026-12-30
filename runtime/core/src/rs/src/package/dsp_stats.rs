//! The DSP stats window on the ColdFire side (docs/plans/profiling.md 13.1, P8d).
//!
//! - `dk_dsp_stats_ctl(on, clear)`: the control words of window 3 (on, clear generation, the block period of the device), written only for the module that owns the span channel.
//! - `dkrt_dsp_stats_feed(tag, a, b)`: `dl_tick` hands every acknowledgement record of the DSP to the mirror (`dkrt_link::stats`).
//! - `dk_dsp_stats_read(out, max)`: the newest complete sweep of the mirror, for the debug module.
use crate::package::resident::dlog;
use crate::package::resident::platform::PLATFORM;
use core::ptr::addr_of_mut;
use dkrt_abi::link::{STATS_CLEAR, STATS_ON, STATS_PERIOD};
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_link::stats::{Mirror, WINDOW_WORDS};
use dkrt_sdk::{E_BUSY, E_CONTEXT, OK};

/// Words `dk_dsp_stats_read` gives: the window and the three counters.
const READ_WORDS: usize = WINDOW_WORDS + 3;

static mut MIRROR: Mirror = Mirror::new();
/// The clear generation the control words last carried (the published sweep belongs to an older one when it differs).
static mut LAST_CLEAR: u32 = 0;

/// Set (the feed) or clear (0) the hook of `dl_tick`. The feed is set while the counters run and only then: with stats off the slot holds stock data.
unsafe fn set_hook(feed: usize) {
    // `core/dsp-link`: `void dl_stats_hook(u32 (*cb)(u32, u32, u32))`, the feed of the stats pages from `dl_tick`. 0 when the image has no such function.
    let hook = crate::package::resident::links::dl_stats_hook();
    if hook == 0 {
        return;
    }
    let set: unsafe extern "C" fn(usize) =
        dkrt_abi::dev_fn!(dkrt_abi::dev_addr::DevAddr::of_fn(hook).get());
    set(feed);
}

/// The generation the mirror expects is set (a page of another one is ignored).
static mut ARMED: bool = false;

/// The owner of the span channel is gone (its `fini`, a failed `init`, or it gave the channel up): the DSP stops counting and streaming (a stopped DSP writes
/// nothing into the slot, which on the Digitone II holds effect-bus audio) and the feed is unhooked. The mirror keeps its last sweep.
pub unsafe fn owner_gone() {
    set_hook(0);
    crate::package::link::lk().set_stats_ctl(STATS_ON, 0);
}

pub fn mirror() -> &'static mut Mirror {
    unsafe { &mut *addr_of_mut!(MIRROR) }
}

/// `dk_dsp_stats_ctl(on, clear)`, an import of the modules (sdk/sdk.toml). Returns 0, `E_CONTEXT` (no module code is running) or `E_BUSY` (the span
/// channel belongs to another module, or to none).
#[no_mangle]
pub unsafe extern "C" fn dk_dsp_stats_ctl(on: u32, clear: u32) -> i32 {
    let me = dlog::current_source();
    if me == 0 {
        return E_CONTEXT;
    }
    if dlog::span_owner() != me {
        return E_BUSY;
    }
    if !ARMED || clear != LAST_CLEAR {
        // the DSP clears its window for the new generation: the sweep the mirror holds, and what it counted, are stale. The block interrupt feeds the mirror:
        // it is masked while the main context starts it again.
        let sr = crate::package::resident::platform::irq_mask();
        LAST_CLEAR = clear;
        ARMED = true;
        mirror().reset_for(clear as u8);
        crate::package::resident::platform::irq_restore(sr);
    }
    set_hook(if on & 1 != 0 {
        dkrt_dsp_stats_feed as usize
    } else {
        0
    });
    let l = crate::package::link::lk();
    l.set_stats_ctl(STATS_ON, on & 1);
    l.set_stats_ctl(STATS_CLEAR, clear);
    l.set_stats_ctl(STATS_PERIOD, PLATFORM.dsp_block_cycles());
    OK
}

/// The record of the acknowledgement slot of one block (called by `dl_tick`). Returns 1 for a stats page, 0 for anything else.
#[no_mangle]
pub unsafe extern "C" fn dkrt_dsp_stats_feed(tag: u32, a: u32, b: u32) -> u32 {
    let m = mirror();
    let before = m.counts.sweeps;
    let took = m.feed(tag, a, b);
    if m.counts.sweeps != before {
        publish_event(m);
    }
    u32::from(took)
}

/// A complete sweep was published (once per sweep, about every 50 blocks): the `DSP_SWEEP` event, so a host waits on it instead of polling PROFILE_DSP. `ev` masks
/// interrupts itself, so this is safe from the block interrupt; the source is the owner of the span channel (the debug module), whose level filter applies.
unsafe fn publish_event(m: &Mirror) {
    let owner = dlog::span_owner();
    // no owner: `ev` would take the source of the module the interrupt hit, so there is no event (the counters are about to stop with the owner anyway)
    if owner == 0 {
        return;
    }
    if let Some((sweep, generation, blocks)) = m.published() {
        let src = (owner as u16) << dkrt_sdk::logk::SOURCE_SHIFT;
        dlog::ev(
            dkrt_sdk::logk::DSP_SWEEP,
            dlog::INFO | src,
            [sweep, generation as u32, blocks, 0, 0],
        );
    }
}

/// `dk_dsp_stats_read(out, max)`, an import of the modules (sdk/sdk.toml): the newest complete sweep and its number, 0 for none. `out` gets at most `max`
/// words of the 103 the call can give: the 100 words of the window (0 when there is no sweep), then the mirror's counters (sweeps published, sweeps ended
/// by a gap, records ignored), which are valid with or without a sweep.
#[no_mangle]
pub unsafe extern "C" fn dk_dsp_stats_read(out: *mut u32, max: u32) -> u32 {
    let mut w = [0u32; READ_WORDS];
    let m = mirror();
    let seq = m.read(array_mut_ref(&mut w)).unwrap_or(0);
    w[WINDOW_WORDS] = m.counts.sweeps;
    w[WINDOW_WORDS + 1] = m.counts.gaps;
    w[WINDOW_WORDS + 2] = m.counts.ignored;
    let n = (max as usize).min(READ_WORDS);
    if !out.is_null() {
        core::ptr::copy_nonoverlapping(w.as_ptr(), out, n);
    }
    seq
}

fn array_mut_ref(w: &mut [u32; READ_WORDS]) -> &mut [u32; WINDOW_WORDS] {
    (&mut w[..WINDOW_WORDS]).try_into().unwrap()
}

#[cfg(test)]
mod tests;
