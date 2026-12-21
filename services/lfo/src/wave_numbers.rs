use crate::shape::MAX_SHAPES;
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::*;

/// The settings key of the sticky map: `MAX_SHAPES` words, big endian (`hash24 << 8 | number`).
pub const SETTING: &[u8] = b"lfo.shapes";

pub(crate) fn words(raw: &[u8; MAX_SHAPES * 4]) -> [u32; MAX_SHAPES] {
    let mut map = [0u32; MAX_SHAPES];
    let mut i = 0;
    while i < MAX_SHAPES {
        map[i] = u32::from_be_bytes([raw[4 * i], raw[4 * i + 1], raw[4 * i + 2], raw[4 * i + 3]]);
        i += 1;
    }
    map
}

pub(crate) fn stored<C: CoreApi>(core: &C) -> [u32; MAX_SHAPES] {
    let mut raw = [0u8; MAX_SHAPES * 4];
    // SAFETY: a plain read of a setting into `raw`
    let got = unsafe { core.settings_get(SETTING, &mut raw) };
    // a map saved for fewer waves (an older file, a narrower ceiling) is a map with the rest empty; anything else is no map
    if got > 0 && got as usize % 4 == 0 && got as usize <= raw.len() {
        raw[got as usize..].fill(0);
        words(&raw)
    } else {
        [0; MAX_SHAPES]
    }
}

pub(crate) fn save<C: CoreApi>(core: &C, map: &[u32; MAX_SHAPES]) -> bool {
    let mut raw = [0u8; MAX_SHAPES * 4];
    let mut i = 0;
    while i < MAX_SHAPES {
        raw[4 * i..4 * i + 4].copy_from_slice(&map[i].to_be_bytes());
        i += 1;
    }
    // SAFETY: a plain write of a setting
    unsafe { core.settings_put(SETTING, &raw) == OK }
}
