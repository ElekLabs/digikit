//! Sticky machine type numbers (docs/design/module-sdk.md 11.5 D7, docs/design/digikit-registry.md "Machine keys").
//!
//! A run-time machine has no fixed type number. Its `.dkm` carries a machine key, `hash24 << 8` (the hash is the low 24 bits of FNV-1a 32 of
//! `<module id>:<machine id>`, the low byte is 0), and the service gives it a number in the run-time range when the boot starts. A key with hash 0 is a pinned number
//! (the low byte). The service remembers the numbers in a map of up to 8 entries (entry = `hash24 << 8 | type`, 0 = empty) in the settings key `machines.types`
//! (32 bytes, 8 words, big endian), so a machine keeps its number while it stays in the map, and a project that names the number keeps playing that machine.
//! Before this service owned it, the map was in the reserved bytes of the selection record: `legacy_state` is read when the settings key is not there yet,
//! the map is saved to the key as soon as it is read, and the old bytes are zeroed once the key holds it (the migration, one release).
//!
//! `settle` (`Provider::settle`) runs once per boot, after the services are loaded and before the first module: it reads the machine keys of every selected module,
//! assigns all numbers in load order and leaves the table `resolve` answers from. Doing it for the whole selection first is what lets the eviction rule see which
//! map entries belong to modules that load in this boot. The map is saved at once, and only when it changed (`dirty`).
//!
//! `TypeNumbers` owns all of it: the table of the boot (`DKRT_ASSIGN`), the map in it and the map carried over a reload. Other parts get `&TypeNumbers` to ask.
//!
//! Rules of the assignment, per machine in load order (`dkrt_sdk::sticky`):
//! 1. the map has an entry for its hash and that number is not taken in this boot: use it (sticky; logged as rule 1);
//! 2. else the lowest number that no map entry references and this boot has not given out; record the entry (rule 0);
//! 3. else drop the lowest-index entry whose hash is not among this boot's machines (logged), take its number, record the entry (rule 0);
//!
//! The keys of one boot are unique: the boot planner refuses a key that two modules provide or one module provides twice (`E_PLAN_KEY`), so the assignment has no rule for a repeat.
pub mod carry;
pub(crate) mod type_tables;
#[cfg(not(feature = "test-support"))]
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::{CoreApi, LOG_INFO};
use dkrt_abi::service::SettleCtx;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::records::{KIND_MACHINE, SERVICE_MACHINE};
use dkrt_sdk::sel::{MAP_KEY, MAP_N};
use dkrt_sdk::sticky::{assign, clean, in_range, Event, Range, STICKY_KEYS};
use dkrt_sdk::*;

/// The owner of the service's settings; the map is its key `MAP_KEY`, on the device.
const OWNER: Owner = Owner::service(dkrt_sdk::sel::MAP_OWNER);

use carry::Carry;

/// The boot's assignment, peekable by the proof tools (`DKRT_ASSIGN`): `magic` "DKAS", `n` machines planned, `dirty` 1 when the map changed.
#[repr(C, align(4))]
pub struct State {
    magic: u32,
    n: usize,
    dirty: u32,
    /// The map as it is now (starts as the stored one, cleaned).
    map: [u32; MAP_N],
    /// Per planned machine: the selection index of its module, its key, its number (0: none was free).
    idx: [u32; STICKY_KEYS],
    key: [u32; STICKY_KEYS],
    ty: [u32; STICKY_KEYS],
}

impl State {
    /// A table with nothing planned and an empty map.
    #[inline(always)]
    pub const fn new() -> State {
        State {
            magic: 0,
            n: 0,
            dirty: 0,
            map: [0; MAP_N],
            idx: [0; STICKY_KEYS],
            key: [0; STICKY_KEYS],
            ty: [0; STICKY_KEYS],
        }
    }
}

impl Default for State {
    fn default() -> State {
        State::new()
    }
}

/// The table at its fixed place: the proof tools read it by this name. `place` takes the reference to it.
#[no_mangle]
pub static mut DKRT_ASSIGN: State = State::new();

/// The reference `TypeNumbers` keeps to the table of the boot: the one to `DKRT_ASSIGN`.
///
/// The service never has two. The file's `init` starts the owner through its cell (`Owner::start`), which refuses a second start (`E_LOADED`) without calling `start_in`
/// while the cell holds a value, and `stop` drops that value before another start. A reload loads a new copy of the file, which has a `DKRT_ASSIGN` of its own.
///
/// # Safety
/// No other reference to `DKRT_ASSIGN` is alive.
#[cfg(not(feature = "test-support"))]
#[inline(always)]
unsafe fn place() -> &'static mut State {
    &mut *addr_of_mut!(DKRT_ASSIGN)
}

/// Host tests: a table of its own for each owner. One test process starts an owner while another is alive (two cores of one suite case), which the device does not.
///
/// # Safety
/// None on the host; `unsafe` as the device's `place`.
#[cfg(feature = "test-support")]
unsafe fn place() -> &'static mut State {
    std::boxed::Box::leak(std::boxed::Box::new(State::new()))
}

/// The run-time machine types of the device (its profile's); a device without a profile has none (an empty range).
pub fn range<C: CoreApi>(core: &C) -> Range {
    match crate::profile(core) {
        Some(p) if p.dyn_types > 0 => Range {
            lo: p.dyn_type_first,
            hi: p.dyn_type_first + p.dyn_types - 1,
        },
        _ => Range { lo: 1, hi: 0 },
    }
}

fn words(raw: &[u8; MAP_N * 4]) -> [u32; MAP_N] {
    let mut map = [0u32; MAP_N];
    let mut i = 0;
    while i < MAP_N {
        map[i] = u32::from_be_bytes([raw[4 * i], raw[4 * i + 1], raw[4 * i + 2], raw[4 * i + 3]]);
        i += 1;
    }
    map
}

/// The stored map: the settings key; while the key is not there, the bytes the selection record kept (`legacy`: true then).
unsafe fn stored<C: CoreApi>(core: &C) -> ([u32; MAP_N], bool) {
    let mut raw = [0u8; MAP_N * 4];
    let got = core.settings_get_from(Scope::Device, &OWNER, MAP_KEY, &mut raw);
    if got.holds(raw.len()) {
        return (words(&raw), false);
    }
    (words(&core.legacy_state()), true)
}

/// Write the map to the settings key; true when it is stored.
unsafe fn save<C: CoreApi>(core: &C, map: &[u32; MAP_N]) -> bool {
    let mut raw = [0u8; MAP_N * 4];
    let mut i = 0;
    while i < MAP_N {
        raw[4 * i..4 * i + 4].copy_from_slice(&map[i].to_be_bytes());
        i += 1;
    }
    core.settings_put(Scope::Device, &OWNER, MAP_KEY, &raw)
        .is_ok()
}

/// The type numbers of the machines: the table of this boot and the map a reload carried over.
pub struct TypeNumbers {
    table: &'static mut State,
    carried: Carry,
}

impl TypeNumbers {
    /// The numbers kept in `table`, with nothing carried.
    #[inline]
    pub fn new(table: &'static mut State) -> TypeNumbers {
        TypeNumbers {
            table,
            carried: Carry::new(),
        }
    }

    /// The numbers kept in `DKRT_ASSIGN` (`place`): the file's owner takes them when it starts.
    ///
    /// # Safety
    /// No other `TypeNumbers` of `DKRT_ASSIGN` is alive: the file has one owner at a time.
    #[inline(always)]
    pub unsafe fn at_its_place() -> TypeNumbers {
        TypeNumbers::new(place())
    }

    /// `at_its_place` in place, over zero bytes (nothing carried): only the table's reference is written.
    ///
    /// # Safety
    /// `at` points to zero bytes of a `TypeNumbers`; as `at_its_place`.
    #[inline(always)]
    pub(crate) unsafe fn init_in(at: *mut TypeNumbers) {
        core::ptr::addr_of_mut!((*at).table).write(place());
    }

    /// Entries of the sticky map in use now.
    pub fn map_used(&self) -> u32 {
        let mut n = 0;
        let mut i = 0;
        while i < MAP_N {
            if self.table.map[i] != 0 {
                n += 1;
            }
            i += 1;
        }
        n
    }

    /// Whether the map holds machine type number `t`: an absent module of that number keeps a MISSING placeholder (a machine row and a parked voice row) while it does.
    /// A pinned number is in no map entry.
    #[inline(always)]
    pub fn holds(&self, t: u32) -> bool {
        let mut i = 0;
        while i < MAP_N {
            let e = self.table.map[i];
            if e != 0 && e & 0xff == t {
                return true;
            }
            i += 1;
        }
        false
    }

    /// The hash of the machine that holds number `t` in the map (0: none).
    #[inline(always)]
    pub fn hash_of(&self, t: u32) -> u32 {
        let mut i = 0;
        while i < MAP_N {
            let e = self.table.map[i];
            if e != 0 && e & 0xff == t {
                return e >> 8;
            }
            i += 1;
        }
        0
    }

    /// The type number of map entry `i` (0 when the entry is empty).
    #[inline(always)]
    pub fn number_at(&self, i: usize) -> u32 {
        let e = self.table.map[i];
        if e == 0 {
            0
        } else {
            e & 0xff
        }
    }

    /// The map as it is now (the old copy's half of a reload's carry).
    #[inline(always)]
    pub(crate) fn map_words(&self) -> [u32; MAP_N] {
        self.table.map
    }

    /// Keep the map the copy before a reload handed over for the next plan of numbers.
    #[inline(always)]
    pub(crate) fn carry(&mut self, map: [u32; MAP_N]) {
        self.carried.keep(map);
    }

    /// The carried map, once: the plan that takes it is the one that numbers the modules of the reload; later plans read the settings key.
    #[inline(always)]
    fn take_carried(&mut self) -> Option<[u32; MAP_N]> {
        self.carried.take()
    }

    /// Assign the numbers of every machine of the selected modules (`Provider::settle`). The map the copy before a reload handed over (`carry`) replaces the stored one
    /// (a copy that did not get its settings write through must not give a number away that the open project still names) and is saved when it differs from the stored one.
    pub unsafe fn plan<C: CoreApi>(&mut self, core: &C, sel: &SettleCtx) {
        let carried = self.take_carried();
        let a = &mut *self.table;
        a.magic = 0x444b_4153; // "DKAS"
        a.n = 0;
        let (stored_map, stored_legacy) = stored(core);
        let (from, legacy) = match carried {
            Some(map) => (map, false),
            None => (stored_map, stored_legacy),
        };
        let r = range(core);
        clean(r, &from, &mut a.map);
        // the machines of the selection, in load order
        let mut k = 0;
        while k < sel.count {
            let keys = sel.keys_of(k, SERVICE_MACHINE, KIND_MACHINE);
            let mut i = 0;
            while i < keys.len() && a.n < STICKY_KEYS {
                a.idx[a.n] = k as u32;
                a.key[a.n] = keys[i];
                a.ty[a.n] = 0;
                a.n += 1;
                i += 1;
            }
            k += 1;
        }
        let n = a.n;
        a.dirty = assign(
            r,
            &from,
            &mut a.map,
            &a.key,
            &mut a.ty,
            n,
            &mut |ev: &Event| {
                let flags = if ev.error { logk::F_ERROR } else { LOG_INFO };
                core.log(ev.kind, flags, ev.args);
            },
        );
        // Save when the map changed or still comes from the old place. A refused write leaves `dirty` set and the old place as it is: the next boot reads the same map, assigns the
        // same numbers and tries again. Once the key holds the map the old bytes are zeroed, so that a later erase of the key cannot bring back a stale map; a refused zeroing
        // is tried again at every boot while the old bytes are not 0.
        if a.dirty != 0
            || (legacy && from != [0; MAP_N])
            || (carried.is_some() && from != stored_map)
        {
            if save(core, &a.map) {
                a.dirty = 0;
            } else {
                a.dirty = 1;
                return;
            }
        }
        if core.legacy_state() != [0u8; 32] {
            core.legacy_state_clear();
        }
    }

    /// The type number for machine key `key` of the module being loaded (the selection index `CoreApi::boot_index`): the number `plan` assigned, a pinned number as it is
    /// (when it is in the run-time range), 0 when there is none.
    pub fn resolve<C: CoreApi>(&self, core: &C, key: u32) -> u32 {
        if key >> 8 == 0 {
            return if in_range(range(core), key) { key } else { 0 }; // a pinned number (0: none)
        }
        let a = &*self.table;
        let at = core.boot_index();
        let mut i = 0;
        while i < a.n {
            if a.key[i] == key && a.idx[i] == at {
                return a.ty[i];
            }
            i += 1;
        }
        0
    }
}

#[cfg(test)]
mod tests;
