//! `StoryDevice`: the device the stories are being drawn for, and what a story may ask about it: what its firmware does on a key combination, from the runtime's tables
//! (`devices/<device>-keys.toml`, `dkrt_abi::stock_combo`), as the shortcuts service answers it on the device.
use dkrt_abi::stock_combo::stock_action;
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;
use patchkit_contract::stock_keys::StockKeys;
use std::ffi::c_char;
use std::sync::atomic::{AtomicU32, Ordering};

/// The runtime id of the device in hand; the renderer draws one device at a time.
static RUNTIME_ID: AtomicU32 = AtomicU32::new(0);

/// The stories drawn from here on are those of the device `short`.
pub fn set(short: &str) -> Result<(), String> {
    let id = StockKeys::embedded()
        .runtime_id(short)
        .ok_or_else(|| format!("{short}: no devices/*-keys.toml"))?;
    RUNTIME_ID.store(id, Ordering::Relaxed);
    Ok(())
}

/// `dk_story_device` of story.h.
#[no_mangle]
pub extern "C" fn dk_story_device() -> u32 {
    RUNTIME_ID.load(Ordering::Relaxed)
}

/// `dk_story_stock_action` of story.h.
#[no_mangle]
pub extern "C" fn dk_story_stock_action(
    hold: u32,
    press: u32,
    count: u32,
    name: *mut c_char,
    max: u32,
) -> i32 {
    let byte = |v: u32| u8::try_from(v).unwrap_or(0);
    let keys = KeyPair::new(byte(hold), KeyRange::new(byte(press), byte(count)));
    let Some(action) = stock_action(RUNTIME_ID.load(Ordering::Relaxed), &keys) else {
        return 0;
    };
    let length = action.len().min((max as usize).saturating_sub(1));
    if max > 0 {
        // SAFETY: the caller's buffer holds `max` bytes, and `length` is below it
        unsafe {
            std::ptr::copy_nonoverlapping(action.as_ptr().cast(), name, length);
            *name.add(length) = 0;
        }
    }
    1
}
