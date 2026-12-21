//! `Lfo`: the owner object of the service. It keeps the keys of the boot's selection and the wave numbers `settle` gave them, its rows of the platform table `lfo_waves`
//! ([`Waves`]) and is the `Provider` of the file: `start` (in the file's `init`: it binds the table, and refuses without one), `settle` (the boot's plan of numbers, kept in
//! the settings key `lfo.shapes`) and `detach` (a module's shapes go: the page's picture first; the lifecycle then vacates its rows, which gives the waves back to the sine). The `Records` part
//! is in `records.rs`, the `Query` part in `query.rs`. The table of shapes stays a named static (`shapes::SHAPES`: the UI hooks of the file reach it by symbol), and so does the table of the WAVE rows (`wave::WAVE`, set at `start`).
use crate::shape::{MAX_SHAPES, NAME_LEN, RANGE, SAMPLES};
use crate::shape_rule::validate;
use crate::shape_table::{self as shapes, slot};
use crate::wave_numbers::{save, stored};
use crate::wave_range::{has_firmware, sync_range, wave_rows};
use crate::waves::Waves;
use core::mem::MaybeUninit;
use dkrt_abi::core_api::{CoreApi, LOG_INFO};
use dkrt_abi::mem::rd32;
use dkrt_abi::provider::{Consumer, Records};
use dkrt_abi::provider::{ConsumerId, Provider, Status};
use dkrt_abi::service::SettleCtx;
use dkrt_abi::service::{check_step, CheckCtx, Problem};
use dkrt_sdk::records::{KIND_LFO_SHAPE, SERVICE_LFO_SHAPE};
use dkrt_sdk::sticky::{assign, clean, Event, STICKY_KEYS};
use dkrt_sdk::*;

#[cfg(target_arch = "m68k")]
extern "C" {
    /// Four words of the file's assembler (`dks/src/hooks-ui.s`): the stock parameter table and the rows of the three WAVE parameters (`dk_fw_` words, resolved by the port
    /// file). A host build has no firmware, so it has no such symbol.
    static DKRT_LFO_FW: [u32; 4];
}

/// The owner object: no key settled, no module in the selection, the table not bound. All-zero bytes are this state (`Provider::start_in`).
pub struct Lfo {
    /// keys in the lists below
    n: usize,
    /// selection index of the module of each key
    at: [u8; STICKY_KEYS],
    key: [u32; STICKY_KEYS],
    /// the wave number `settle` gave each key
    num: [u32; STICKY_KEYS],
    /// modules of the selection
    modules: usize,
    /// the service's rows of the platform table `lfo_waves`
    waves: Waves,
}

impl Lfo {
    /// The service's rows of the table of added waves.
    pub fn waves(&self) -> &Waves {
        &self.waves
    }

    /// Shapes that the module with consumer id `owner` keeps (0 when `owner` is 0: no live job runs), by the table's consumers.
    pub(crate) fn own_shapes<C: CoreApi>(&self, core: &C, owner: u8) -> usize {
        (0..MAX_SHAPES as u32)
            .filter(|i| owner != 0 && self.waves.consumer(core, RANGE.lo + i) == owner)
            .count()
    }

    /// The wave number of the shape key `key` of the module at selection index `at` (0: none was given).
    pub fn number_of(&self, at: u32, key: u32) -> u32 {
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
    pub(crate) fn provided(&self, at: u32, key: u32) -> bool {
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

/// The firmware words of the WAVE rows, given to `wave` (what the file's `setup` did before the owner). A host build has no firmware: nothing is set, and the service
/// writes no row.
fn bind_firmware() {
    #[cfg(target_arch = "m68k")]
    // SAFETY: the four words are the file's own data, resolved by the loader before `init`
    unsafe {
        crate::wave_range::set_firmware(
            core::ptr::read_volatile(core::ptr::addr_of!(DKRT_LFO_FW[0])),
            [
                core::ptr::read_volatile(core::ptr::addr_of!(DKRT_LFO_FW[1])),
                core::ptr::read_volatile(core::ptr::addr_of!(DKRT_LFO_FW[2])),
                core::ptr::read_volatile(core::ptr::addr_of!(DKRT_LFO_FW[3])),
            ],
        );
    }
}

impl<C: CoreApi> Provider<C> for Lfo {
    /// The state is made where it lives: all-zero bytes are the initial state (`tests/state.rs` checks it), so this is one fill. Then the table of the
    /// image is bound: without one the service does not start (`E_MISSING`), so no shape is ever accepted that no LFO could play.
    fn start_in(core: &C, slot: &mut MaybeUninit<Lfo>) -> Result<(), Status> {
        bind_firmware();
        // SAFETY: every field of `Lfo` is valid as zero bytes (integers, arrays of them and the unbound `Waves`).
        let lfo = unsafe {
            slot.as_mut_ptr().write_bytes(0, 1);
            &mut *slot.as_mut_ptr()
        };
        lfo.waves.open(core)
    }

    /// A module unloads (also one that never attached, or only in part): its shapes leave, the page's picture first, and the WAVE maximum follows the highest number that is left
    /// (the stock pair when none is). The wave goes back to the sine when the lifecycle vacates the module's rows, which comes after this call and writes no value of the service's.
    fn detach(&mut self, core: &C, consumer: ConsumerId) {
        let owner = consumer.get();
        let mut i = 0;
        while i < MAX_SHAPES {
            if self.waves.consumer(core, RANGE.lo + i as u32) == owner {
                // the hook gives the page the stock picture first
                // SAFETY: `i` is a slot of the table; one writer at a time
                unsafe { crate::shape_pictures::retract(i) };
                shapes::free(i);
            }
            i += 1;
        }
        // the highest number may be lower now, or no shape is left: the stock pair goes back
        // SAFETY: UI task
        unsafe { crate::wave_range::sync_range(core) };
    }

    /// The boot's plan of numbers: each shape key of the selection gets a number from the sticky map in the setting `lfo.shapes`, and the map is saved when it changed.
    fn settle(&mut self, core: &C, sel: &SettleCtx) {
        self.n = 0;
        self.modules = sel.count.min(dkrt_sdk::SEL_V1_PATHS);
        // the numbers of this device: its table's (the widest range when the table is unbound, which `start` refuses)
        let range = self.waves.range(core).unwrap_or(RANGE);
        let from = stored(core);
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
            save(core, &map);
        }
    }
}

/// The records of this service in a validated `register` section (a kind number is local to its service).
unsafe fn each(reg: *const u8, f: impl FnMut(u32, *const u8)) {
    dkrt_abi::registry::each_of(reg, dkheader::name_hash("lfo"), f)
}

impl<C: CoreApi> Records<C> for Lfo {
    fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
        validate(kind, bodies, report)
    }

    fn check(&mut self, core: &C, step: u32, c: &CheckCtx) -> Result<(), Status> {
        let refusal = if step == check_step::RECORDS {
            // the module's shapes meet the rule (`validate`: count, names, key once, samples), and each key is one the module's KEYS entry lists
            let mut bodies: [&[u8]; MAX_SHAPES + 1] = [&[]; MAX_SHAPES + 1];
            let mut n = 0;
            let mut r = OK;
            let at = core.boot_index();
            // SAFETY: `c.reg` is the section the registry walker checked.
            unsafe {
                each(c.reg, |kind, b| {
                    if kind == KIND_LFO_SHAPE {
                        if n <= MAX_SHAPES {
                            bodies[n] = core::slice::from_raw_parts(b, crate::shape_rule::BODY_LEN);
                        }
                        n += 1;
                        if !self.provided(at, rd32(b)) {
                            r = E_FORMAT;
                        }
                    }
                });
            }
            let mut first = OK;
            let shown = if n < bodies.len() { n } else { bodies.len() };
            // more than MAX_SHAPES records: the count problem is the first
            // a module without shapes has nothing to check (the walker runs this step for every module)
            if n > 0 {
                crate::shape_rule::check_set(&bodies[..shown], &mut |p: Problem| {
                    if first == OK {
                        first = p.code;
                    }
                });
            }
            if first != OK {
                first
            } else {
                r
            }
        } else if step == check_step::ROWS {
            // every key has a wave number, and the table has room (the shapes of the module being reloaded are given back before its new file loads). A number is never
            // held by another module: `settle` gives one number to each key, and the planner refuses a repeated key.
            let mut r = OK;
            let mut add = 0;
            let at = core.boot_index();
            // SAFETY: as above.
            unsafe {
                each(c.reg, |kind, b| {
                    if kind == KIND_LFO_SHAPE && r == OK {
                        let number = self.number_of(at, rd32(b));
                        if slot(number).is_none() || !self.waves().holds(core, number) {
                            r = E_TABLE_FULL;
                        }
                        add += 1;
                    }
                });
            }
            if r == OK
                && shapes::used() - self.own_shapes(core, core.live_op() as u8) + add
                    > self.waves().capacity(core)
            {
                r = E_TABLE_FULL;
            }
            // the WAVE rows must take the maximum (`sync_range`): the image has the registry's parameter table
            if r == OK
                && add > 0
                && has_firmware()
                // SAFETY: this is the UI task; `core` is the bound core API
                && unsafe { wave_rows(core) }.is_none()
            {
                r = E_NO_REGISTRY;
            }
            r
        } else {
            OK
        };
        if refusal == OK {
            Ok(())
        } else {
            Err(refusal)
        }
    }

    fn apply(
        &mut self,
        core: &C,
        kind: u32,
        body: &[u8],
        consumer: &Consumer<'_>,
    ) -> Result<(), Status> {
        if kind != KIND_LFO_SHAPE {
            return Ok(());
        }
        if body.len() < crate::shape_rule::BODY_LEN {
            return Err(E_FORMAT);
        }
        let owner = consumer.id().get();
        // SAFETY: `body` holds `BODY_LEN` bytes, the key is its first word
        let key = unsafe { rd32(body.as_ptr()) };
        let i = match slot(self.number_of(core.boot_index(), key)) {
            Some(i) => i,
            None => return Err(E_TABLE_FULL),
        };
        // defence in depth: `settle` gives each key its own number, so a number is never held by another module (the table refuses it: `E_BUSY`)
        let number = RANGE.lo + i as u32;
        let held = self.waves().consumer(core, number);
        let mut replaced = None;
        if held != 0 && held != owner {
            // the module being replaced (`live_op`) still holds its own until its teardown: the row goes to the new file, and the teardown finds it taken
            if u32::from(held) != core.live_op() {
                return Err(E_TYPE_USED);
            }
            replaced = crate::shape_table::shape(number).map(|old| (held, old));
            self.waves().release(core, number)?;
        }
        let mut name = [0u8; NAME_LEN];
        name.copy_from_slice(&body[4..4 + NAME_LEN]);
        let mut samples = [0i16; SAMPLES];
        let mut s = 0;
        let mut neg = false;
        while s < SAMPLES {
            samples[s] = i16::from_be_bytes([body[8 + 2 * s], body[9 + 2 * s]]);
            neg |= samples[s] < 0;
            s += 1;
        }
        // the LFO plays the samples from the platform table: a table without the wave refuses before anything changes
        if let Err(e) = self.waves().put(core, number, owner, key, &samples) {
            // a refusal changes nothing: the replaced module keeps the wave it had (the release above was only to make room for the put)
            if let Some((was, old)) = replaced {
                let _ = self.waves().put(core, number, was, key, &old);
            }
            return Err(e);
        }
        shapes::put(i, !neg, name, &samples);
        // the page's picture (UI task): published last, after the table entry
        // SAFETY: `i` is a slot of the table; one writer at a time (the service's apply and detach)
        unsafe { crate::shape_pictures::publish(i, &samples, !neg) };
        // the WAVE maximum reaches the new number (UI task reads it; a write of one word)
        // SAFETY: UI task
        match unsafe { sync_range(core) } {
            OK => Ok(()),
            e => Err(e),
        }
    }
}
