//! The example modules of machines: what each declares (its `init` puts the entries where the core gives them from), their keys and the `Module` that the suite and the own tests load.
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::profiles::DN2;
use dkrt_sdk::records::{KIND_MACHINE, SERVICE_MACHINE};
use dkrt_test_support::contract::{Dsp, Init, Module};

use super::DYN_TYPE_FIRST;

#[path = "../declared/mod.rs"]
mod declared;
pub use declared::Module as Entries;

/// The entries of the module that loads.
pub fn declares(i: &mut Init, entries: &Entries) {
    let owner = i.rec as u8 + 1;
    i.core
        .declared
        .borrow_mut()
        .insert(owner, entries.0.clone());
}

/// The machine keys of the keys tables of the two modules (`hash24 << 8`).
pub const KEY_A: u32 = 0x00a1_0100;
pub const KEY_B: u32 = 0x00b2_0200;
/// The key of the module that is refused while its records apply.

pub fn c(s: &'static [u8]) -> *const u8 {
    assert_eq!(s.last(), Some(&0));
    s.as_ptr()
}

/// `tests/fixtures/modules/sine`: the machine `sine` (index 0), its page and the parameter Level (default 127).
pub fn sine(i: &mut Init) {
    let mut d = Entries::new();
    let m = d.machine("Sine", "SIN");
    d.knob_page(m, "Sine", "SINE");
    d.knob(m, "Level", "LEVEL", 127);
    declares(i, &d);
}

/// A second machine with two parameters, one with its own range: what `sine` is for another module key.
pub fn sine_two(i: &mut Init) {
    let mut d = Entries::new();
    let m = d.machine("Sine Two", "SN2");
    d.knob_page(m, "Sine Two", "SINE2");
    d.knob(m, "Level", "LEVEL", 100);
    let tone = d.knob(m, "Tone", "TONE", 10);
    d.parameter(tone).max = 100 << 8;
    declares(i, &d);
}

/// The machine of `sine` for another module key set: the key of `sine`, the same rows (one page, one parameter), other names, default and range.
pub fn sine_alt(i: &mut Init) {
    let mut d = Entries::new();
    let m = d.machine("Sine Alt", "ALT");
    d.knob_page(m, "Sine Alt", "ALTP");
    let depth = d.knob(m, "Depth", "DEPTH", 33);
    (d.parameter(depth).min, d.parameter(depth).max) = (5 << 8, 90 << 8);
    declares(i, &d);
}

pub fn native_page(i: &mut Init) {
    let mut d = Entries::new();
    let m = d.machine("Late", "LAT");
    d.knob_page(m, "LATE", "L");
    let start = d.knob(m, "Start", "START", 0);
    let flags = (i.core.device == DN2.id) as u32;
    let on_start = dkrt_sdk::declaration::BIND_PARAM;
    d.canvas(
        m,
        "LATE",
        flags,
        [0x4100, 0x4200, 0x88],
        &[(0, on_start, start)],
    );
    // the Digitone II's native pages come in pairs (the second is the wave page); the Digitakt II has one page, without flags (record version 1)
    if i.core.device == DN2.id {
        d.canvas(
            m,
            "LATE WAVE",
            2,
            [0x4300, 0x4400, 0x99],
            &[(4, on_start, start)],
        );
    }
    declares(i, &d);
}

pub fn keys_of(mk: &[u32]) -> KeysCopy {
    let mut k = KeysCopy::empty();
    k.machine_rows = 1;
    k.param_rows = 2;
    k.page_rows = 1;
    for key in mk {
        k.add_key(SERVICE_MACHINE, KIND_MACHINE, *key).unwrap();
    }
    k
}
pub fn keys_a() -> KeysCopy {
    keys_of(&[KEY_A])
}
pub fn keys_b() -> KeysCopy {
    keys_of(&[KEY_B])
}
/// The number of the first run-time machine, pinned (a key with hash 0): no sticky map entry holds it.
pub fn keys_pinned() -> KeysCopy {
    keys_of(&[DYN_TYPE_FIRST])
}
/// Three more pinned numbers (hash 0), in the run-time range, in no map entry.
pub fn keys_pinned_other() -> KeysCopy {
    keys_of(&[DYN_TYPE_FIRST + 5])
}
pub fn keys_pinned_third() -> KeysCopy {
    keys_of(&[DYN_TYPE_FIRST + 6])
}
pub fn keys_pinned_last() -> KeysCopy {
    keys_of(&[DYN_TYPE_FIRST + 7])
}
/// A keys table without the machine's row: the commit refuses its machine (`E_DECL_ID`).
pub fn keys_none() -> KeysCopy {
    keys_of(&[])
}

pub fn module(sel: u32, keys: fn() -> KeysCopy, init: fn(&mut Init), salt: u32) -> Module {
    Module {
        sel,
        keys,
        groups: &[],
        init,
        dsp: Dsp {
            voices: 1,
            salt,
            ..Dsp::default()
        },
    }
}
