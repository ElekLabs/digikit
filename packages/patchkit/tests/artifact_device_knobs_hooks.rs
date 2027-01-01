//! The hooks of the device-knobs service (`services/device-knobs/dks/src/hooks.s`, the same code on every device) on the ColdFire core, without firmware: each routine
//! runs over a made-up stack until it jumps to its tail. The test sees what it calls with which arguments, and that it keeps every register, the flags and the stack.
//!
//! The test assembles `hooks.s` with the m68k-elf toolchain and skips without it (`DIGI_REQUIRE_TOOLCHAINS=1` makes that a failure, as the gate sets it).

mod common;

use coldfire::{Bus, Cpu};
use common::Ram;
use patchkit::build::{cf, toolchain::Env};
use patchkit::link;
use std::collections::BTreeMap;
use std::path::Path;

const LOAD: u32 = 0x1000;
const STACK: u32 = 0xf000;
/// The tail of the routine under test: the run ends when the pc gets there.
const TAIL: u32 = 0x7000;
/// What the routines call (`services/device-knobs/dks/src/hooks.rs`), each with its count of arguments.
const CALLS: [(&str, u32, u32); 3] = [
    ("dkn_sound_written", 0x7100, 1),
    ("dkn_kit_written", 0x7200, 1),
    ("dkn_kit_copied", 0x7300, 3),
];
/// The flags the caller had: X, N, V (not Z, not C), so that a lost `ccr` shows.
const CCR: u16 = 0x1a;
const SUPERVISOR: u16 = 0x2000;
const D0: u32 = 0xd0d0_0000;
const A0: u32 = 0xa0a0_0000;
/// The two words at the top of the site's stack: a Sound object, or the bytes of a kit.
const TOP: [u32; 2] = [0x1111_2222, 0x3333_4444];

/// The calls that `routine` makes: the name and the arguments. `None` without the toolchain.
fn run(routine: &str) -> Option<Vec<(&'static str, Vec<u32>)>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let env = Env::new(&root);
    if !env.m68k_or_skip() {
        return None;
    }
    let source = root.join("services/device-knobs/dks/src/hooks.s");
    let object = cf::cf_object(&env, &[source], &[], false).unwrap();
    let mut externs: BTreeMap<String, u64> = CALLS
        .iter()
        .map(|(name, at, _)| (name.to_string(), u64::from(*at)))
        .collect();
    for name in [
        "sound_load",
        "sound_paste",
        "sound_clear",
        "sound_undo",
        "kit_assigned",
        "kit_filled",
        "kit_cleared",
        "kit_pasted",
        "kit_restored",
    ] {
        externs.insert(format!("device_knobs_t_{name}"), u64::from(TAIL));
    }
    let l = link::link(&object, u64::from(LOAD), &externs).unwrap();
    let mut ram = Ram(vec![0; 0x1_0000]);
    ram.0[LOAD as usize..LOAD as usize + l.image.len()].copy_from_slice(&l.image);
    ram.write32(STACK, TOP[0]).unwrap();
    ram.write32(STACK + 4, TOP[1]).unwrap();
    let mut cpu = Cpu::new();
    cpu.pc = l.symbols[routine] as u32;
    cpu.sr = SUPERVISOR | CCR;
    cpu.a[7] = STACK;
    for r in 0..8 {
        cpu.d[r] = D0 + r as u32;
    }
    for r in 0..7 {
        cpu.a[r] = A0 + r as u32;
    }
    let start = (cpu.d, cpu.a);
    let mut calls = Vec::new();
    let mut steps = 0;
    while cpu.pc != TAIL {
        if let Some((name, _, args)) = CALLS.iter().find(|c| c.1 == cpu.pc) {
            let sp = cpu.a[7];
            calls.push((
                *name,
                (1..=*args)
                    .map(|n| ram.read32(sp + 4 * n).unwrap())
                    .collect(),
            ));
            // a C function may change these; the routine gives them back
            (cpu.d[0], cpu.d[1], cpu.a[0], cpu.a[1]) = (1, 2, 3, 4);
            cpu.sr = SUPERVISOR;
            cpu.pc = ram.read32(sp).unwrap();
            cpu.a[7] = sp + 4;
            continue;
        }
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.last_exception, None, "{routine}: exception");
        steps += 1;
        assert!(steps < 100, "{routine}: does not end");
    }
    assert_eq!((cpu.d, cpu.a), start, "{routine}: every register is kept");
    assert_eq!(cpu.sr, SUPERVISOR | CCR, "{routine}: the flags are kept");
    assert_eq!(
        (ram.read32(STACK).unwrap(), ram.read32(STACK + 4).unwrap()),
        (TOP[0], TOP[1]),
        "{routine}: the site's stack"
    );
    Some(calls)
}

#[test]
fn a_write_of_one_sound_gives_the_sound_object_at_the_top_of_the_stack() {
    for routine in [
        "dkn_sound_load",
        "dkn_sound_paste",
        "dkn_sound_clear",
        "dkn_sound_undo",
    ] {
        let Some(calls) = run(routine) else { return };
        assert_eq!(calls, [("dkn_sound_written", vec![TOP[0]])], "{routine}");
    }
}

#[test]
fn a_write_of_a_kit_gives_the_record_in_d0() {
    for routine in [
        "dkn_kit_assigned",
        "dkn_kit_filled",
        "dkn_kit_cleared",
        "dkn_kit_pasted",
    ] {
        let Some(calls) = run(routine) else { return };
        assert_eq!(calls, [("dkn_kit_written", vec![D0])], "{routine}");
    }
}

#[test]
fn an_undo_of_a_kit_gives_the_record_the_copy_and_the_bytes() {
    let Some(calls) = run("dkn_kit_restored") else {
        return;
    };
    assert_eq!(calls, [("dkn_kit_copied", vec![D0, A0, TOP[0]])]);
}
