//! The device object `dkrt_dev` (struct `DkrtDevice` of `abi.toml`): the facts that differ between devices, as data. The runtime is one image
//! for all devices and has no device value in its code; `patchkit gen` writes the object from the device files (the `gas-dkdv` kind of
//! module.toml) and patchkit places it in `cf.expansion` with the runtime. This module is the one reader of the object: `RealPlatform` (`platform.rs`) fills
//! its `DeviceProfile` from it, and the rest of the runtime asks the profile (`crate::platform::profile()`, `Platform::has_dsp` and the other facts); a service takes
//! its profile from the generated table by device id. Host tests run `RealPlatform` as a device profile (`platform::with_profile`), so only `valid` and the
//! tests of this file read the object.
#![cfg_attr(test, allow(dead_code))]
use core::ptr::addr_of;
use core::sync::atomic::{AtomicU8, Ordering};
use dkrt_sdk::{DkrtDevice, DEV_HAS_DSP, DEV_HAS_SAFE_KEY, DEV_HAS_SDHC, DEV_HAS_STORE, DEV_MAGIC, DEV_VERSION, MACHINE_ROWS};

extern "C" {
    static dkrt_dev: DkrtDevice;
}

fn d() -> &'static DkrtDevice {
    unsafe { &*addr_of!(dkrt_dev) }
}

/// The capability bits of the object.
fn caps() -> u32 {
    d().caps
}

/// Does the device have the capability `cap` (`DEV_HAS_*`)? An object this runtime cannot read (`valid`) has none.
pub fn has(cap: u32) -> bool {
    valid() && caps() & cap != 0
}

pub fn has_dsp() -> bool {
    has(DEV_HAS_DSP)
}

pub fn has_store() -> bool {
    has(DEV_HAS_STORE)
}

pub fn has_sdhc() -> bool {
    has(DEV_HAS_SDHC)
}

/// The firmware key index held at power-on for safe mode, `None` when the device has no such key.
pub fn safe_key() -> Option<u32> {
    has(DEV_HAS_SAFE_KEY).then(|| d().safe_key)
}

/// Is `a` an address of the cached DDR window?
pub fn ddr_contains(a: u32) -> bool {
    let (base, bytes) = (d().ddr_cached_base, d().ddr_bytes);
    a >= base && a - base < bytes
}

/// The cached DDR window: its base and size.
pub fn ddr_base() -> u32 {
    d().ddr_cached_base
}

pub fn ddr_bytes() -> u32 {
    d().ddr_bytes
}

/// The RAM a soft reset is assumed to keep: its base and size.
pub fn keep_base() -> u32 {
    d().keep_base
}

pub fn keep_bytes() -> u32 {
    d().keep_bytes
}

/// The eSDHC controller of the card (`has_sdhc`).
pub fn esdhc_base() -> u32 {
    d().esdhc_base
}

/// DSP cycles in one block (0 without a DSP).
pub fn dsp_block_cycles() -> u32 {
    d().dsp_block_cycles
}

/// The run-time machine types: the first number and the count (0 without a DSP).
pub fn dyn_type_first() -> u32 {
    d().dyn_type_first
}

pub fn dyn_types() -> u32 {
    d().dyn_types
}

/// The tracks of the device (0: the device file gives none).
pub fn tracks() -> u32 {
    if valid() {
        d().tracks
    } else {
        0
    }
}

/// The panel code of each logical key, as the profile carries them (`patchkit gen` writes 1 to 255, or 0 for a key the device lacks). An object this runtime cannot read has none.
pub fn key_codes() -> [u8; dkrt_abi::platform::KEY_SLOTS] {
    if valid() {
        core::array::from_fn(|i| d().key_codes[i] as u8)
    } else {
        [0; dkrt_abi::platform::KEY_SLOTS]
    }
}

/// The bits of a key event's flags word (`[input.key_flags]`); an object this runtime cannot read gets the usual bits.
pub fn key_flags() -> dkrt_abi::platform::KeyFlagBits {
    use dkrt_abi::platform::KeyFlagBits;
    if valid() {
        KeyFlagBits {
            press: d().key_flag_press as u8,
            func: d().key_flag_func as u8,
            repeat: d().key_flag_repeat as u8,
            release: d().key_flag_release as u8,
        }
    } else {
        KeyFlagBits { press: 0, func: 1, repeat: 3, release: 4 }
    }
}

/// Is `t` one of the run-time machine types?
pub fn is_dyn_type(t: u32) -> bool {
    t >= d().dyn_type_first && t - d().dyn_type_first < d().dyn_types
}

/// Validity of the object: 0 not checked yet, 1 valid, 2 invalid. The object is constant, so one check answers for the whole run.
static CHECKED: AtomicU8 = AtomicU8::new(0);

/// Is the object one this runtime reads? Its magic, its version, a size that has every field the runtime knows, and a number of machine types
/// that is the runtime's table size (`MACHINE_ROWS`) or 0 (a device without run-time machines uses no machine rows). The DSP capability is no part of the rule: the peer-CPU device
/// has run-time machine types and no `DEV_HAS_DSP` (an invalid object makes every capability read false, the store included). Checked once, on the
/// first call (`init_once` makes it); the answer is kept.
pub fn valid() -> bool {
    match CHECKED.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let ok = check(d());
            CHECKED.store(if ok { 1 } else { 2 }, Ordering::Relaxed);
            ok
        }
    }
}

/// The rules of `valid` for one object.
fn check(o: &DkrtDevice) -> bool {
    o.magic == DEV_MAGIC
        && o.version == DEV_VERSION
        && o.size as usize >= core::mem::size_of::<DkrtDevice>()
        && (o.dyn_types as usize == MACHINE_ROWS || o.dyn_types == 0)
}

#[cfg(test)]
mod tests;
