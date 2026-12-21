//! `Lfo`: the owner of the service. It holds the parts and is the `Provider`, the `Records` and (in `query.rs`) the `Query` of the file, so every change of state goes
//! through one of its verbs: `settle` (the boot's numbers), `add_shape` (a module's shape: decide, take, publish) and `detach` (a module's shapes go).
//!
//! ```text
//!               Lfo
//!   WaveNumbers  Waves  ShapeTable  ShapePictures  WaveRange
//!                      shape (types and limits)
//! ```
//!
//! The parts import `shape` and nothing of each other; this file is the only one that knows them all. The table of shapes and the pictures stay named statics behind their owners
//! (the UI hooks of the file read them by symbol, and never enter `Lfo`).
use crate::picture::draw;
use crate::shape::{ShapeRecord, BODY_LEN, MAX_SHAPES, RANGE};
use crate::shape_pictures::ShapePictures;
use crate::shape_rule::validate;
use crate::shape_table::{self as shapes, slot, ShapeTable};
use crate::wave_numbers::WaveNumbers;
use crate::wave_range::WaveRange;
use crate::waves::Waves;
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::rd32;
use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Records, Status};
use dkrt_abi::service::SettleCtx;
use dkrt_abi::service::{check_step, CheckCtx, Problem};
use dkrt_sdk::records::KIND_LFO_SHAPE;
use dkrt_sdk::*;

#[cfg(target_arch = "m68k")]
extern "C" {
    /// Four words of the file's assembler (`dks/src/hooks-ui.s`): the stock parameter table and the rows of the three WAVE parameters (`dk_fw_` words, resolved by the port
    /// file). A host build has no firmware, so it has no such symbol.
    static DKRT_LFO_FW: [u32; 4];
}

/// What the loader resolves on the card, on a host: the four words of `DKRT_LFO_FW`, which a host test sets before the service starts. Zero: no firmware, and the service writes no row.
#[cfg(not(target_arch = "m68k"))]
pub static HOST_FW: [core::sync::atomic::AtomicU32; 4] =
    [const { core::sync::atomic::AtomicU32::new(0) }; 4];

/// The owner object: no key settled, no module in the selection, the table not bound. All-zero bytes are this state (`Provider::start_in`).
pub struct Lfo {
    /// the wave number of each shape key of the boot's selection
    numbers: WaveNumbers,
    /// the service's rows of the platform table `lfo_waves`
    waves: Waves,
    /// the name and samples of each loaded shape
    shapes: ShapeTable,
    /// the pictures the MOD page draws
    pictures: ShapePictures,
    /// the maximum of the WAVE parameter
    range: WaveRange,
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
        self.numbers.number_of(at, key)
    }

    /// The stock parameter table and the rows of the three WAVE parameters: where the maximum of the WAVE parameter is written (`init` gives them from the file's words; a host
    /// build with no firmware gives none, and the service then writes no row).
    fn bind_wave_rows(&mut self, table: u32, rows: [u32; 3]) {
        self.range.bind(table, rows);
    }

    /// Gives a module's shape the wave number of its key, in three steps. Decide: the number exists and is free (or is the module being replaced's), and the WAVE rows can take the
    /// new maximum. Take: the table's row goes to the module; a refusal puts the replaced module's wave back. Publish, which cannot fail: the shape, its picture and the maximum.
    /// A refusal at any step leaves the state as it was, except when the replaced module's wave cannot be put back: then its shape is removed and logged.
    fn add_shape<C: CoreApi>(
        &mut self,
        core: &C,
        module: ConsumerId,
        record: &ShapeRecord,
    ) -> Result<(), Status> {
        let owner = module.get();
        // decide
        let number = self.numbers.number_of(core.boot_index(), record.key());
        slot(number).ok_or(E_TABLE_FULL)?;
        // `settle` gives each key its own number, so a shape of another module never holds it (defence in depth: `E_TYPE_USED`); a row held with no shape of ours is another
        // user's of the table, so the table has no row for this key (`E_TABLE_FULL`)
        let held = self.waves.consumer(core, number);
        // the module being replaced (`live_op`) still holds its own until its teardown: the row goes to the new file, and the teardown finds it taken
        if held != 0 && held != owner && u32::from(held) != core.live_op() {
            return Err(if shapes::shape(number).is_some() {
                E_TYPE_USED
            } else {
                E_TABLE_FULL
            });
        }
        self.range.check(core)?;
        // take
        let mut replaced = None;
        if held != 0 && held != owner {
            replaced = shapes::shape(number).map(|old| (held, old));
            self.waves.release(core, number)?;
        }
        // the LFO plays the samples from the platform table: a table without the wave refuses before anything changes
        if let Err(e) = self
            .waves
            .put(core, number, owner, record.key(), record.samples())
        {
            // a refusal changes nothing: the replaced module keeps the wave it had (the release above was only to make room for the put)
            if let Some((was, old)) = replaced {
                if self
                    .waves
                    .put(core, number, was, record.key(), &old)
                    .is_err()
                {
                    // the old shape has no wave and no owner: it goes, so that the state matches the log
                    self.shapes.free(number);
                    self.pictures.retract(number);
                    self.range.follow(core, shapes::highest());
                    log_wave_lost(core, was, number);
                }
            }
            return Err(e);
        }
        // publish: the page's picture comes last, after the table entry
        self.shapes.keep(number, record);
        self.pictures
            .publish(number, &draw(record.samples()), record.unipolar());
        self.range.follow(core, shapes::highest());
        Ok(())
    }
}

/// The wave of the module `was` could not be put back after a refused takeover: its row plays the stock sine. `MOD_LOG` at error level, source the module, value the wave number.
fn log_wave_lost<C: CoreApi>(core: &C, was: u8, number: u32) {
    // SAFETY: a plain log entry
    unsafe {
        core.log(
            logk::MOD_LOG,
            logk::F_ERROR | (was as u16) << logk::SOURCE_SHIFT,
            [
                u32::from_be_bytes(*b"lfo:"),
                u32::from_be_bytes(*b" los"),
                u32::from_be_bytes(*b"t wa"),
                u32::from_be_bytes(*b"ve  "),
                number,
            ],
        )
    };
}

impl<C: CoreApi> Provider<C> for Lfo {
    /// The state is made where it lives: all-zero bytes are the initial state (`tests/state.rs` checks it), so this is one fill. Then the table of the
    /// image is bound: without one the service does not start (`E_MISSING`), so no shape is ever accepted that no LFO could play.
    fn start_in(core: &C, slot: &mut MaybeUninit<Lfo>) -> Result<(), Status> {
        // SAFETY: every field of `Lfo` is valid as zero bytes (integers, arrays of them and the unbound parts).
        let lfo = unsafe {
            slot.as_mut_ptr().write_bytes(0, 1);
            &mut *slot.as_mut_ptr()
        };
        #[cfg(target_arch = "m68k")]
        // SAFETY: the four words are the file's own data, resolved by the loader before `init`
        unsafe {
            lfo.bind_wave_rows(
                core::ptr::read_volatile(core::ptr::addr_of!(DKRT_LFO_FW[0])),
                [
                    core::ptr::read_volatile(core::ptr::addr_of!(DKRT_LFO_FW[1])),
                    core::ptr::read_volatile(core::ptr::addr_of!(DKRT_LFO_FW[2])),
                    core::ptr::read_volatile(core::ptr::addr_of!(DKRT_LFO_FW[3])),
                ],
            );
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            use core::sync::atomic::Ordering::Relaxed;
            lfo.bind_wave_rows(
                HOST_FW[0].load(Relaxed),
                [
                    HOST_FW[1].load(Relaxed),
                    HOST_FW[2].load(Relaxed),
                    HOST_FW[3].load(Relaxed),
                ],
            );
        }
        // the statics the UI hooks read are part of the state too: a start finds none of an earlier copy's shapes (the lifecycle detached its modules first, so on the card there are none)
        for i in 0..MAX_SHAPES as u32 {
            lfo.pictures.retract(RANGE.lo + i);
            lfo.shapes.free(RANGE.lo + i);
        }
        lfo.waves.open(core)
    }

    /// A module unloads (also one that never attached, or only in part): its shapes leave, the page's picture first, and the WAVE maximum follows the highest number that is left
    /// (the stock pair when none is). The wave goes back to the sine when the lifecycle vacates the module's rows, which comes after this call and writes no value of the service's.
    /// Safe to repeat.
    fn detach(&mut self, core: &C, consumer: ConsumerId) {
        let owner = consumer.get();
        let mut i = 0;
        while i < MAX_SHAPES {
            let number = RANGE.lo + i as u32;
            if self.waves.consumer(core, number) == owner {
                // the hook gives the page the stock picture first
                self.pictures.retract(number);
                self.shapes.free(number);
            }
            i += 1;
        }
        // the highest number may be lower now, or no shape is left: the stock pair goes back
        self.range.follow(core, shapes::highest());
    }

    /// The boot's plan of numbers (`WaveNumbers::settle`), over this device's table: the widest range when the table is unbound, which `start` refuses.
    fn settle(&mut self, core: &C, sel: &SettleCtx) {
        let range = self.waves.range(core).unwrap_or(RANGE);
        self.numbers.settle(core, sel, range);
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
                            bodies[n] = core::slice::from_raw_parts(b, BODY_LEN);
                        }
                        n += 1;
                        if !self.numbers.provides(at, rd32(b)) {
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
            // the WAVE rows must take the maximum (`WaveRange::follow`): the image has the registry's parameter table
            if r == OK && add > 0 {
                if let Err(e) = self.range.check(core) {
                    r = e;
                }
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
        let record = ShapeRecord::parse(body)?;
        self.add_shape(core, consumer.id(), &record)
    }
}
