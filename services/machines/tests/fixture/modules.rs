//! The example modules of machines: the builder calls of their `init`, their keys and the `Module` that the suite and the own tests load.
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::profiles::DN2;
use dkrt_sdk::records::{KIND_MACHINE, SERVICE_MACHINE};
use dkrt_svc_machines::machines::Machines;
use dkrt_test_support::contract::{Dsp, Init, Module};
use dkrt_test_support::{subject, FakeCore};

use super::DYN_TYPE_FIRST;

/// The builder calls of a module's `init`, on the owner that the suite's driver started.
pub mod build {
    use super::*;

    pub unsafe fn add_machine(
        core: &FakeCore,
        ctx: *mut u8,
        index: u32,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        subject::<Machines, _>(|m| m.builder().add_machine(core, ctx, index, name, short))
    }

    pub unsafe fn machine_add_page(
        core: &FakeCore,
        mach: *mut u8,
        name: *const u8,
        short: *const u8,
    ) -> *mut u8 {
        subject::<Machines, _>(|m| m.builder().machine_add_page(core, mach, name, short))
    }

    pub unsafe fn page_add_param(
        core: &FakeCore,
        p: *mut u8,
        name: *const u8,
        short: *const u8,
        def: u32,
    ) -> *mut u8 {
        subject::<Machines, _>(|m| m.builder().page_add_param(core, p, name, short, def))
    }

    pub unsafe fn param_range(core: &FakeCore, prm: *mut u8, min: u32, max: u32) {
        subject::<Machines, _>(|m| m.builder().param_range(core, prm, min, max))
    }

    pub unsafe fn page_canvas(
        core: &FakeCore,
        p: *mut u8,
        flags: u32,
        draw: u32,
        input: u32,
        arg: u32,
    ) {
        subject::<Machines, _>(|m| m.builder().page_canvas(core, p, flags, draw, input, arg))
    }

    pub unsafe fn page_bind(core: &FakeCore, p: *mut u8, prm: *mut u8, slot: u32) {
        subject::<Machines, _>(|m| m.builder().page_bind(core, p, prm, slot))
    }
}

/// The machine keys of the keys tables of the two modules (`hash24 << 8`).
pub const KEY_A: u32 = 0x00a1_0100;
pub const KEY_B: u32 = 0x00b2_0200;
/// The key of the module that is refused while its records apply.

pub fn c(s: &'static [u8]) -> *const u8 {
    assert_eq!(s.last(), Some(&0));
    s.as_ptr()
}

/// `tests/fixtures/modules/sine/src/module.c`: the machine `sine` (index 0), its page and the parameter Level (default 127).
pub fn sine(i: &mut Init) {
    unsafe {
        let m = build::add_machine(i.core, i.ctx(), 0, c(b"Sine\0"), c(b"SIN\0"));
        let p = build::machine_add_page(i.core, m, c(b"Sine\0"), c(b"SINE\0"));
        build::page_add_param(i.core, p, c(b"Level\0"), c(b"LEVEL\0"), 127);
    }
}

/// A second machine with two parameters, one with its own range: what `sine` is for another module key.
pub fn sine_two(i: &mut Init) {
    unsafe {
        let m = build::add_machine(i.core, i.ctx(), 0, c(b"Sine Two\0"), c(b"SN2\0"));
        let p = build::machine_add_page(i.core, m, c(b"Sine Two\0"), c(b"SINE2\0"));
        build::page_add_param(i.core, p, c(b"Level\0"), c(b"LEVEL\0"), 100);
        let t = build::page_add_param(i.core, p, c(b"Tone\0"), c(b"TONE\0"), 10);
        build::param_range(i.core, t, 0, 100);
    }
}

/// The machine of `sine` for another module key set: the key of `sine`, the same rows (one page, one parameter), other names, default and range.
pub fn sine_alt(i: &mut Init) {
    unsafe {
        let m = build::add_machine(i.core, i.ctx(), 0, c(b"Sine Alt\0"), c(b"ALT\0"));
        let p = build::machine_add_page(i.core, m, c(b"Sine Alt\0"), c(b"ALTP\0"));
        let l = build::page_add_param(i.core, p, c(b"Depth\0"), c(b"DEPTH\0"), 33);
        build::param_range(i.core, l, 5, 90);
    }
}

pub fn native_page(i: &mut Init) {
    unsafe {
        let m = build::add_machine(i.core, i.ctx(), 0, c(b"Late\0"), c(b"LAT\0"));
        let knobs = build::machine_add_page(i.core, m, c(b"LATE\0"), c(b"L\0"));
        let start = build::page_add_param(i.core, knobs, c(b"Start\0"), c(b"START\0"), 0);
        let ctl = build::machine_add_page(i.core, m, c(b"LATE\0"), c(b"L\0"));
        build::page_canvas(
            i.core,
            ctl,
            (i.core.device == DN2.id) as u32,
            0x4100,
            0x4200,
            0x88,
        );
        build::page_bind(i.core, ctl, start, 0);
        // the Digitone II's native pages come in pairs (the second is the wave page); the Digitakt II has one page, without flags (record version 1)
        if i.core.device == DN2.id {
            let wave = build::machine_add_page(i.core, m, c(b"LATE WAVE\0"), c(b"L\0"));
            build::page_canvas(i.core, wave, 2, 0x4300, 0x4400, 0x99);
            build::page_bind(i.core, wave, start, 4);
        }
    }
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
/// A keys table without the machine's row: the commit refuses the builder calls (`E_DECL_ID`).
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
