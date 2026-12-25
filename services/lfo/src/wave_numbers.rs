//! `lfo` service, the wave numbers: which number each shape key has, across boots. A key is `hash24 << 8` of a module's shape; its number comes from the sticky allocator
//! (`dkrt_sdk::sticky`), whose map is kept in the settings key [`SETTING`], so a sound that names a number keeps its shape while the module stays in the map.
//! [`WaveNumbers`] is the owner: `settle` plans the numbers of a boot's selection, `number_of` and `provides` answer for it.
use crate::shape::MAX_SHAPES;
use dkrt_abi::core_api::{CoreApi, LOG_INFO};
use dkrt_abi::service::SettleCtx;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::records::{KIND_LFO_SHAPE, SERVICE_LFO_SHAPE};
use dkrt_sdk::sticky::{assign, clean, Event, Range, STICKY_KEYS};
use dkrt_sdk::*;

/// The service's settings on the device (`lfo.<key>`).
const OWNER: Owner = Owner::service(b"lfo");
/// The settings key of the sticky map (`lfo.shapes`): `MAX_SHAPES` words, big endian (`hash24 << 8 | number`).
const SHAPES: &[u8] = b"shapes";

/// The keys of the boot's selection and the wave numbers `settle` gave them. All-zero bytes are the state before the first `settle`.
pub struct WaveNumbers {
    /// keys in the lists below
    n: usize,
    /// selection index of the module of each key
    at: [u8; STICKY_KEYS],
    key: [u32; STICKY_KEYS],
    /// the wave number `settle` gave each key
    num: [u32; STICKY_KEYS],
    /// modules of the selection
    modules: usize,
}

impl WaveNumbers {
    fn words(raw: &[u8; MAX_SHAPES * 4]) -> [u32; MAX_SHAPES] {
        let mut map = [0u32; MAX_SHAPES];
        let mut i = 0;
        while i < MAX_SHAPES {
            map[i] =
                u32::from_be_bytes([raw[4 * i], raw[4 * i + 1], raw[4 * i + 2], raw[4 * i + 3]]);
            i += 1;
        }
        map
    }

    fn stored<C: CoreApi>(core: &C) -> [u32; MAX_SHAPES] {
        let mut raw = [0u8; MAX_SHAPES * 4];
        // SAFETY: a plain read of a setting into `raw`
        let got = unsafe { core.settings_get_from(Scope::Device, &OWNER, SHAPES, &mut raw) };
        let got = got.status().max(0) as usize;
        // a map saved for fewer waves (an older file, a narrower ceiling) is a map with the rest empty; anything else is no map
        if got > 0 && got % 4 == 0 && got <= raw.len() {
            raw[got..].fill(0);
            Self::words(&raw)
        } else {
            [0; MAX_SHAPES]
        }
    }

    fn save<C: CoreApi>(core: &C, map: &[u32; MAX_SHAPES]) -> bool {
        let mut raw = [0u8; MAX_SHAPES * 4];
        let mut i = 0;
        while i < MAX_SHAPES {
            raw[4 * i..4 * i + 4].copy_from_slice(&map[i].to_be_bytes());
            i += 1;
        }
        // SAFETY: a plain write of a setting
        unsafe {
            core.settings_put(Scope::Device, &OWNER, SHAPES, &raw)
                .is_ok()
        }
    }

    /// The boot's plan of numbers: each shape key of the selection gets a number from the sticky map in the setting `lfo.shapes` (within `range`, the numbers of this
    /// device's table), and the map is saved when it changed.
    pub(crate) fn settle<C: CoreApi>(&mut self, core: &C, sel: &SettleCtx, range: Range) {
        self.n = 0;
        self.modules = sel.count.min(dkrt_sdk::SEL_V1_PATHS);
        let from = Self::stored(core);
        let mut map = [0u32; MAX_SHAPES];
        clean(range, &from, &mut map);
        let mut k = 0;
        while k < self.modules {
            // the shape keys of the module (none for one the plan refused)
            let mut keys = [0u32; 8];
            // the copy holds the largest table, so `Err` (a copy too small) does not occur; such a module would have no shapes
            let have = dkrt_abi::keys::keys_of(
                core,
                k as u32,
                SERVICE_LFO_SHAPE,
                KIND_LFO_SHAPE,
                &mut keys,
            )
            .unwrap_or(0);
            let mut i = 0;
            while i < have && self.n < STICKY_KEYS {
                self.at[self.n] = k as u8;
                self.key[self.n] = keys[i];
                self.num[self.n] = 0;
                self.n += 1;
                i += 1;
            }
            k += 1;
        }
        let n = self.n;
        let dirty = assign(
            range,
            &from,
            &mut map,
            &self.key,
            &mut self.num,
            n,
            &mut |ev: &Event| {
                let flags = if ev.error { logk::F_ERROR } else { LOG_INFO };
                // SAFETY: a plain log entry
                unsafe { core.log(ev.kind, flags, ev.args) };
            },
        );
        // a refused write is tried again at the next boot: the same map gives the same numbers
        if dirty != 0 {
            Self::save(core, &map);
        }
    }

    /// The wave number of the shape key `key` of the module at selection index `at` (0: none was given).
    pub(crate) fn number_of(&self, at: u32, key: u32) -> u32 {
        let mut i = 0;
        while i < self.n {
            if self.key[i] == key && self.at[i] as u32 == at {
                return self.num[i];
            }
            i += 1;
        }
        0
    }

    /// Is `key` among the shape keys the module at selection index `at` provides (its `KEYS` entry)? True when no `settle` ran for that index (a host without a boot).
    pub(crate) fn provides(&self, at: u32, key: u32) -> bool {
        if at as usize >= self.modules {
            return true;
        }
        let mut i = 0;
        while i < self.n {
            if self.at[i] as u32 == at && self.key[i] == key {
                return true;
            }
            i += 1;
        }
        false
    }
}
