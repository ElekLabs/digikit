//! What `lfo` gives the shared suite: three example shape modules and what the service holds. The call lists below stand for the shared fixture
//! `tests/fixtures/modules/lfo-shape`: its `init` makes one `dk_record_add` of an `lfo_shape` record (the shape id is the module's key, then a ramp of 32 samples).
use dkrt_abi::mem::FwMem;
use dkrt_abi::provider::ProviderRow;
use dkrt_sdk::records::{KIND_LFO_SHAPE, LEN_LFO_SHAPE};
use dkrt_service_suite::{subject, Dsp, FakeCore, Init, Module, OwnerGuard, ServiceFixture};
use dkrt_service_suite::{Changed, KeysCopy, Modules};
use dkrt_svc_lfo::shape::SAMPLES;
use dkrt_svc_lfo::shape_pictures as graph;
use dkrt_svc_lfo::shape_table::{name_of, shape, used};
use std::sync::atomic::{AtomicU32, Ordering};

#[path = "support/mod.rs"]
mod support;

// the service file's source: its `service!` call is the one place that lists the parts
// the entries of the hooks are the addresses of the row only (the assembler is the card's)
#[allow(dead_code)]
#[path = "../dks/src/lib.rs"]
mod file;
pub use file::DK_SVC_OWNER;

pub struct LfoFixture;

/// How many times `fire_hook` ran each entry (`hook_calls`): the entries are empty on the host, so the count sits beside the call.
static NAME_CALLS: AtomicU32 = AtomicU32::new(0);
static NAME3_CALLS: AtomicU32 = AtomicU32::new(0);
static GRAPH_CALLS: AtomicU32 = AtomicU32::new(0);

/// The keys that stand for `DK_KEY_SHAPE` of three modules (the key derives from the module id: `hash24 << 8`).
const SHAPE_A: u32 = 0x00a1_0100;
const SHAPE_B: u32 = 0x00b2_0200;
const SHAPE_BAD: u32 = 0x00c3_0300;

/// `tests/fixtures/modules/lfo-shape/src/module.c`: the shape record with `key`, the name RAMP and a ramp from `from` in steps of 2048 (`from` is at most -30721, so the last sample fits i16).
fn lfo_shape(init: &mut Init, key: u32, from: i16) {
    let mut body = key.to_be_bytes().to_vec();
    body.extend_from_slice(b"RAMP");
    for i in 0..SAMPLES as i32 {
        body.extend_from_slice(&((from as i32 + 2048 * i) as i16).to_be_bytes());
    }
    assert_eq!(body.len() + 8, LEN_LFO_SHAPE as usize);
    init.record(KIND_LFO_SHAPE, &body);
}

fn a(init: &mut Init) {
    lfo_shape(init, SHAPE_A, -31744);
}
fn b(init: &mut Init) {
    lfo_shape(init, SHAPE_B, -31000);
}
/// The shape key of `a` with other samples.
fn a_changed(init: &mut Init) {
    lfo_shape(init, SHAPE_A, -30800);
}
/// A key of 0 is no shape: the service refuses it at the check.
fn bad(init: &mut Init) {
    lfo_shape(init, 0, -31744);
}

/// The fixture image's parameter table: the stock table at `STOCK`, its RAM copy at `COPY` (`P_TABLE`), 60-byte rows, the registry from row 300, and the WAVE rows of the three LFOs
/// (codes 79, 89 and 99) holding 0..0x600 with the default 0x100, 0 and 0 in the copy.
const STOCK: u32 = 0x1000;
const COPY: u32 = 0x8000;
const CODES: [u32; 3] = [79, 89, 99];

/// A module of one shape: no machine keys, its shape key the group of kind `KIND_LFO_SHAPE` of the header table (`CoreApi::keys_of`).
fn module(sel: u32, groups: &'static [(u32, &'static [u32])], init: fn(&mut Init)) -> Module {
    Module {
        sel,
        keys: KeysCopy::empty,
        groups,
        init,
        dsp: Dsp::default(),
    }
}

impl ServiceFixture for LfoFixture {
    type Service = file::Owner;

    fn row() -> &'static ProviderRow {
        file::dk_svc_row()
    }

    /// `a_changed` has the key of `a` and other samples. `refused` has the key 0, which the check refuses.
    fn modules() -> Modules {
        Modules {
            a: module(0, &[(KIND_LFO_SHAPE, &[SHAPE_A])], a),
            a_changed: Changed::Module(module(0, &[(KIND_LFO_SHAPE, &[SHAPE_A])], a_changed)),
            b: module(1, &[(KIND_LFO_SHAPE, &[SHAPE_B])], b),
            refused: module(2, &[(KIND_LFO_SHAPE, &[SHAPE_BAD])], bad),
        }
    }

    /// The table of shapes: how many, who owns the numbers the keys of the modules got, the name and the first and last samples of what is kept.
    fn state(core: &FakeCore) -> Vec<u32> {
        let mut v = vec![used() as u32];
        for key in [SHAPE_A, SHAPE_B] {
            // modules `a` and `b` are at selection indexes 0 and 1
            let num =
                subject::<file::Owner, _>(|l| l.number_of(if key == SHAPE_A { 0 } else { 1 }, key));
            v.push(num);
            v.push(subject::<file::Owner, _>(|l| l.waves().consumer(core, num)) as u32);
            v.push(name_of(num).map_or(0, u32::from_be_bytes));
            v.push(shape(num).map_or(0xffff, |s| {
                s[0] as u16 as u32 | (s[SAMPLES - 1] as u16 as u32) << 16
            }));
            // what the image's table plays for the number: the samples of the shape, or nothing (the stock sine)
            v.push(support::playing(core, num).map_or(0xffff, |s| {
                s[0] as u16 as u32 | (s[SAMPLES - 1] as u16 as u32) << 16
            }));
        }
        // the pictures the page draws for the shapes
        v.push(graph::digest());
        // the maximum of the WAVE rows: the highest loaded number << 8, the stock 0x600 when none is loaded
        for c in CODES {
            v.push(unsafe { core.rd(COPY + 60 * c + 12) });
        }
        v
    }

    fn image(core: &mut FakeCore) {
        let mut t = vec![0u32; 90];
        t[20] = COPY;
        t[27] = 60;
        t[23] = 300;
        core.set_rows_info(t);
        support::with_waves(core, 8);
        for (c, def) in CODES.iter().zip([0x100, 0, 0]) {
            unsafe {
                core.wr(COPY + 60 * c + 8, 0);
                core.wr(COPY + 60 * c + 12, 0x600);
                core.wr(COPY + 60 * c + 16, def);
            }
        }
        support::set_firmware(STOCK, CODES.map(|c| STOCK + 60 * c));
    }

    fn salt_same() -> &'static [(&'static str, &'static str)] {
        &[
            ("memory", "the maximum of the WAVE rows is the highest loaded number << 8, and A and a_changed have the same key, so the same number"),
            ("dsp", "an LFO shape has no DSP section"),
            ("settings", "a load writes no setting"),
        ]
    }

    /// `check` refuses a table that is too full or an id kept already, and `Records::apply` has no other limit: no late refusal.
    fn rules() -> bool {
        true
    }

    fn owner() -> Option<OwnerGuard> {
        Some(OwnerGuard {
            start: || {
                file::dk_svc_start().expect("start");
            },
            stop: file::dk_svc_stop,
            hold: |f| {
                DK_SVC_OWNER.run((), |_| f());
            },
            refused: || DK_SVC_OWNER.refused(),
        })
    }

    /// The name and graph formatters of the MOD page, with a wave that no shape is loaded for: they read the static tables and do not enter the owner.
    fn fire_hook(name: &str) -> bool {
        let mut buf = [0u8; 8];
        let mut flag = 0u8;
        match name {
            // SAFETY: `buf` holds the width plus a NUL, `flag` one byte
            "cf.lfo.hook.wave_name" => unsafe {
                NAME_CALLS.fetch_add(1, Ordering::Relaxed);
                file::hooks::dk_lfo_name(7 << 8, buf.as_mut_ptr(), 7);
            },
            "cf.lfo.hook.wave_name3" => unsafe {
                NAME3_CALLS.fetch_add(1, Ordering::Relaxed);
                file::hooks::dk_lfo_name(7 << 8, buf.as_mut_ptr(), 3);
            },
            "cf.lfo.hook.graph_vec" => unsafe {
                GRAPH_CALLS.fetch_add(1, Ordering::Relaxed);
                file::hooks::dk_lfo_graph(7, 0, &mut flag);
            },
            _ => return false,
        }
        true
    }

    fn hook_calls(name: &str) -> u32 {
        match name {
            "cf.lfo.hook.wave_name" => NAME_CALLS.load(Ordering::Relaxed),
            "cf.lfo.hook.wave_name3" => NAME3_CALLS.load(Ordering::Relaxed),
            "cf.lfo.hook.graph_vec" => GRAPH_CALLS.load(Ordering::Relaxed),
            other => panic!("lfo has no hook {other}"),
        }
    }
}
