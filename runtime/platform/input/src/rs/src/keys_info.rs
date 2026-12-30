//! The info table `input_keys_info` (name "input_keys_info" in module.toml): the calls and the tables that other modules and the device tests read. Version 3.
//! Words are pointer-sized link-time constants. A reader checks the magic and `version >= 3` before it uses a word past the first five.

use crate::image::{key_capture_state, key_dropped};
use crate::seams::{
    key_claim, key_new_down, key_route_set, key_subscribe, key_unsubscribe, key_unwind,
};
use dkrt_input_keys::{Counters, DroppedCounters, DroppedReleases, KeyCapture, KEYS, SLOTS};

const MAGIC: u32 = 0x4b45_5953; // 'KEYS'
const VERSION: u32 = 3;

/// The words, in this order: magic, version, slots, the six calls, the capture table and its length, the counters and their number, the counters of the dropped releases and their number.
#[repr(C)]
pub struct KeysInfo {
    magic: usize,
    version: usize,
    slots: usize,
    subscribe: extern "C" fn(Option<dkrt_input_keys::Subscriber>) -> i32,
    unsubscribe: extern "C" fn(Option<dkrt_input_keys::Subscriber>) -> i32,
    new_down: extern "C" fn(u32) -> i32,
    claim: extern "C" fn(u32, u32),
    route_set: extern "C" fn(Option<dkrt_input_keys::RouteFn>),
    unwind: extern "C" fn(u32, u32),
    /// One receiver word per firmware key index.
    capture: *const u32,
    capture_len: usize,
    /// One word per counter, in the order of the `Counters` struct.
    counters: *const u32,
    counters_len: usize,
    /// The dropped releases' counters, in the order of `DroppedCounters`: lost, delivered.
    dropped: *const u32,
    dropped_len: usize,
}

// SAFETY: the table is constant: the pointers name statics of the image.
unsafe impl Sync for KeysInfo {}

const WORDS: usize = 15;
const _: () = assert!(core::mem::size_of::<KeysInfo>() == WORDS * core::mem::size_of::<usize>());

#[no_mangle]
pub static input_keys_info: KeysInfo = KeysInfo {
    magic: MAGIC as usize,
    version: VERSION as usize,
    slots: SLOTS,
    subscribe: key_subscribe,
    unsubscribe: key_unsubscribe,
    new_down: key_new_down,
    claim: key_claim,
    route_set: key_route_set,
    unwind: key_unwind,
    capture: KeyCapture::entry_words(key_capture_state.get()),
    capture_len: KEYS,
    counters: KeyCapture::counter_words(key_capture_state.get()),
    counters_len: Counters::WORDS,
    dropped: DroppedReleases::counter_words(&raw const key_dropped),
    dropped_len: DroppedCounters::WORDS,
};
