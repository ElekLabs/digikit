//! The six hooks of the project service (`services/project/dks/src/hooks.s`) on the ColdFire core, without firmware: each routine runs over a made-up stack and a flat RAM
//! until it jumps to its tail, and the test reads `DKRT_PROJECT_PENDING` (100 bytes: slot_val +0, slot_flag +4, save_slot +8, save_flag +12, the clear bitmap +16, the
//! paste bitmap +32, slot_stamp +48, save_stamp +52, start_slot +56, start_flag +60, start_stamp +64, save_name +68 and start_name +84) and the registers. The clear of several projects walks a vector of 32-bit slots of the stock firmware, which no device test covers.
//!
//! The test assembles `hooks.s` with the m68k-elf toolchain and skips without it (`DIGI_REQUIRE_TOOLCHAINS=1` makes that a failure, as the gate sets it).

mod common;

use coldfire::{Bus, Cpu};
use common::Ram;
use patchkit::build::{cf, toolchain::Env};
use patchkit::link::{self, Linked};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

const LOAD: u32 = 0x1000;
/// The record the hooks write.
const PENDING: u32 = 0x6000;
const PENDING_LEN: usize = 100;
/// The firmware's variable that holds the Project (`project_project_ptr`), the object, its data, the live stamp at `data + 8` and the live name at `data + 0xc`.
const PROJECT_PTR: u32 = 0x6800;
const PROJECT: u32 = 0x6900;
const DATA: u32 = 0x6a00;
const STAMP: u32 = 0x1234_5678;
const NAME: &[u8; 16] = b"A NAME OF SIXTEE";
/// The tail of each routine (`project_t_*`): the run ends when the pc gets there.
const TAILS: [(&str, &str, u32); 6] = [
    ("project_hook_start", "project_t_start", 0x7050),
    ("project_hook_slot", "project_t_slot", 0x7000),
    ("project_hook_save", "project_t_save", 0x7010),
    ("project_hook_clear_one", "project_t_clear_one", 0x7020),
    ("project_hook_clear_many", "project_t_clear_many", 0x7030),
    ("project_hook_paste", "project_t_paste", 0x7040),
];
const STACK: u32 = 0xf000;
/// The clear of several projects: `job` at 0x38(SP), `*job` at `JOB`, `**job` at `CELL` is the vector object `VEC` (begin at +0, end at +4) over the slots at `VECTOR`.
const VECTOR: u32 = 0x9000;
const JOB: u32 = 0x8000;
const CELL: u32 = 0x8100;
const VEC: u32 = 0x8200;
/// The flags the caller had: X, N, V (not Z, not C), so that a lost `ccr` shows.
const CCR: u16 = 0x1a;
const SUPERVISOR: u16 = 0x2000;

fn linked() -> Option<&'static Linked> {
    static L: OnceLock<Option<Linked>> = OnceLock::new();
    L.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let env = Env::new(&root);
        if !env.m68k_or_skip() {
            return None;
        }
        let object = cf::cf_object(
            &env,
            &[root.join("services/project/dks/src/hooks.s")],
            &[],
            false,
        )
        .unwrap();
        let mut externs: BTreeMap<String, u64> = BTreeMap::new();
        externs.insert("DKRT_PROJECT_PENDING".into(), PENDING as u64);
        externs.insert("project_project_ptr".into(), PROJECT_PTR as u64);
        for (_, tail, at) in TAILS {
            externs.insert(tail.into(), at as u64);
        }
        Some(link::link(&object, LOAD as u64, &externs).unwrap())
    })
    .as_ref()
}

/// What a run starts with: the registers the hook reads, over the canaries.
struct Entry {
    /// Overrides of D0 .. D7.
    d: Vec<(usize, u32)>,
    /// Memory words to put before the run (address, value).
    words: Vec<(u32, u32)>,
    /// The 100 bytes of `DKRT_PROJECT_PENDING` before the run.
    pending: [u8; PENDING_LEN],
}

impl Entry {
    fn new() -> Entry {
        Entry {
            d: vec![],
            words: vec![],
            pending: [0; PENDING_LEN],
        }
    }
    fn d(mut self, n: usize, v: u32) -> Entry {
        self.d.push((n, v));
        self
    }
    fn word(mut self, at: u32, v: u32) -> Entry {
        self.words.push((at, v));
        self
    }
}

/// The record after a run, and the stack and the memory around it.
struct Done {
    pending: [u8; PENDING_LEN],
}

/// Run `routine` over a live project of `STAMP` and check what no hook may change: the stack pointer at the tail, every register, the flags, and the words of the caller's
/// stack above the entry's pointer.
fn run(routine: &str, e: &Entry) -> Done {
    let l = linked().expect("checked by the caller");
    let (_, _, tail) = TAILS.iter().find(|t| t.0 == routine).copied().unwrap();
    let mut ram = Ram(vec![0; 0x1_0000]);
    ram.0[LOAD as usize..LOAD as usize + l.image.len()].copy_from_slice(&l.image);
    ram.0[PENDING as usize..PENDING as usize + PENDING_LEN].copy_from_slice(&e.pending);
    for (at, v) in [
        (PROJECT_PTR, PROJECT),
        (PROJECT + 0x10, DATA),
        (DATA + 8, STAMP),
    ] {
        ram.write32(at, v).unwrap();
    }
    ram.0[DATA as usize + 0xc..DATA as usize + 0x1c].copy_from_slice(NAME);
    for (at, v) in &e.words {
        ram.write32(*at, *v).unwrap();
    }
    let above = ram.0[STACK as usize..STACK as usize + 0x100].to_vec();
    let mut cpu = Cpu::new();
    cpu.pc = l.symbols[routine] as u32;
    cpu.sr = SUPERVISOR | CCR;
    cpu.a[7] = STACK;
    for r in 0..8 {
        cpu.d[r] = 0xd0d0_0000 + r as u32;
    }
    for r in 0..7 {
        cpu.a[r] = 0xa0a0_0000 + r as u32;
    }
    for (n, v) in &e.d {
        cpu.d[*n] = *v;
    }
    let start = (cpu.d, cpu.a);
    let mut steps = 0;
    while cpu.pc != tail {
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.last_exception, None, "{routine}: exception");
        steps += 1;
        assert!(steps < 5_000, "{routine}: does not end");
    }
    assert_eq!(
        cpu.a[7], STACK,
        "{routine}: the tail gets the entry's stack pointer"
    );
    for r in 0..8 {
        assert_eq!(cpu.d[r], start.0[r], "{routine}: d{r} is kept");
    }
    for r in 0..7 {
        assert_eq!(cpu.a[r], start.1[r], "{routine}: a{r} is kept");
    }
    assert_eq!(
        cpu.sr & 0xff,
        CCR,
        "{routine}: the condition codes are kept"
    );
    assert_eq!(cpu.sr & 0xff00, SUPERVISOR, "{routine}: the mode is kept");
    // the hook saves its registers below the entry's stack pointer: the words above it are not touched
    assert_eq!(
        &ram.0[STACK as usize..STACK as usize + 0x100],
        &above[..],
        "{routine}: the stack above"
    );
    let mut pending = [0u8; PENDING_LEN];
    pending.copy_from_slice(&ram.0[PENDING as usize..PENDING as usize + PENDING_LEN]);
    Done { pending }
}

/// The record with the bits `slots` set in the bitmap at `base` (16 bytes: byte slot/8, bit slot%8).
fn with_bits(mut p: [u8; PENDING_LEN], base: usize, slots: &[u32]) -> [u8; PENDING_LEN] {
    for s in slots {
        p[base + (*s / 8) as usize] |= 1 << (*s % 8);
    }
    p
}

macro_rules! needs_toolchain {
    () => {
        if linked().is_none() {
            return;
        }
    };
}

/// The record with a slot, its flag and the live stamp at those offsets, and with the live name at `name_at`.
fn with_save(
    slot_at: usize,
    flag_at: usize,
    stamp_at: usize,
    slot: u32,
    name_at: Option<usize>,
) -> [u8; PENDING_LEN] {
    let mut p = [0u8; PENDING_LEN];
    p[slot_at..slot_at + 4].copy_from_slice(&slot.to_be_bytes());
    p[flag_at..flag_at + 4].copy_from_slice(&1u32.to_be_bytes());
    p[stamp_at..stamp_at + 4].copy_from_slice(&STAMP.to_be_bytes());
    if let Some(at) = name_at {
        p[at..at + 16].copy_from_slice(NAME);
    }
    p
}

/// The entry of a save records a slot 0 to 127 (at 8(sp)) with the live stamp; the mirror's own save (0x80) is none.
#[test]
fn the_start_of_a_save_is_recorded_for_a_slot_0_to_127() {
    needs_toolchain!();
    for slot in [0u32, 7, 127, 128, 0xffff_ffff] {
        let done = run("project_hook_start", &Entry::new().word(STACK + 8, slot));
        let want = if slot <= 127 {
            with_save(56, 60, 64, slot, Some(84))
        } else {
            [0; PENDING_LEN]
        };
        assert_eq!(done.pending, want, "slot {slot:#x}");
    }
}

/// The setter records the slot it is given, whatever it is (-1 is "no project"), and the call that sets the current slot again too.
#[test]
fn the_slot_setter_records_the_slot_it_is_given() {
    needs_toolchain!();
    for slot in [0u32, 3, 127, 128, 0xffff_ffff] {
        let done = run("project_hook_slot", &Entry::new().word(STACK + 4, slot));
        assert_eq!(
            done.pending,
            with_save(0, 4, 48, slot, None),
            "slot {slot:#x}"
        );
    }
}

/// A save is recorded when the card write succeeded (the low byte of D0 is not 0) and the slot (D3) is 0 to 127 (the mirror save has 0x80).
#[test]
fn a_save_is_recorded_for_a_successful_write_of_a_slot_0_to_127() {
    needs_toolchain!();
    for (d0, d3, recorded) in [
        (1u32, 7u32, true),
        (0xff, 0, true),
        (0x1_0001, 127, true),
        (0, 7, false),
        (0x100, 7, false),
        (0xffff_ff00, 7, false),
        (1, 128, false),
        (1, 0xffff_ffff, false),
    ] {
        let done = run("project_hook_save", &Entry::new().d(0, d0).d(3, d3));
        let want = if recorded {
            with_save(8, 12, 52, d3, Some(68))
        } else {
            [0; PENDING_LEN]
        };
        assert_eq!(done.pending, want, "d0 {d0:#x}, d3 {d3}");
    }
}

/// With no project yet the stamp and the name of a save are 0: the service refuses such a save.
#[test]
fn a_save_with_no_project_records_no_stamp_and_no_name() {
    needs_toolchain!();
    for (routine, slot_at, flag_at, stamp_at, name_at) in [
        ("project_hook_start", 56, 60, 64, 84),
        ("project_hook_save", 8, 12, 52, 68),
    ] {
        for pointer in [PROJECT_PTR, PROJECT + 0x10] {
            let mut entry = Entry::new()
                .word(STACK + 8, 3)
                .d(0, 1)
                .d(3, 3)
                .word(pointer, 0);
            entry.pending[stamp_at..stamp_at + 4].copy_from_slice(&[0xff; 4]);
            entry.pending[name_at..name_at + 16].copy_from_slice(&[0xff; 16]);
            let mut want = [0u8; PENDING_LEN];
            want[slot_at..slot_at + 4].copy_from_slice(&3u32.to_be_bytes());
            want[flag_at..flag_at + 4].copy_from_slice(&1u32.to_be_bytes());
            let done = run(routine, &entry);
            assert_eq!(done.pending, want, "{routine}, null at {pointer:#x}");
        }
    }
}

/// The clear of one project: the slot is at `**job`; one bit of the clear bitmap, and the bits that were there stay.
#[test]
fn the_clear_of_one_project_sets_the_bit_of_its_slot() {
    needs_toolchain!();
    let entry = |slot: u32| {
        Entry::new()
            .word(STACK + 0x3c, JOB)
            .word(JOB, CELL)
            .word(CELL, slot)
    };
    for slot in [0u32, 1, 7, 8, 100, 127] {
        let done = run("project_hook_clear_one", &entry(slot));
        assert_eq!(
            done.pending,
            with_bits([0; PENDING_LEN], 16, &[slot]),
            "slot {slot}"
        );
    }
    for slot in [128u32, 1000, 0xffff_ffff] {
        let done = run("project_hook_clear_one", &entry(slot));
        assert_eq!(
            done.pending, [0; PENDING_LEN],
            "slot {slot} is not a project"
        );
    }
    let mut before = Entry::new();
    before.pending = with_bits([0; PENDING_LEN], 16, &[2, 127]);
    let before = before.word(STACK + 0x3c, JOB).word(JOB, CELL).word(CELL, 5);
    let done = run("project_hook_clear_one", &before);
    assert_eq!(
        done.pending,
        with_bits([0; PENDING_LEN], 16, &[2, 5, 127]),
        "the bits kept"
    );
}

/// The entry of the clear of several projects: `**job` is the vector object (begin, end) of 32-bit slots at `VECTOR`.
fn many(slots: &[u32]) -> Entry {
    many_range(slots, VECTOR, VECTOR + 4 * slots.len() as u32)
}

fn many_range(slots: &[u32], begin: u32, end: u32) -> Entry {
    let mut e = Entry::new()
        .word(STACK + 0x38, JOB)
        .word(JOB, CELL)
        .word(CELL, VEC)
        .word(VEC, begin)
        .word(VEC + 4, end);
    for (i, s) in slots.iter().enumerate() {
        e = e.word(VECTOR + 4 * i as u32, *s);
    }
    e
}

#[test]
fn the_clear_of_no_projects_records_nothing() {
    needs_toolchain!();
    let done = run("project_hook_clear_many", &many(&[]));
    assert_eq!(done.pending, [0; PENDING_LEN]);
}

#[test]
fn the_clear_of_one_project_in_a_vector_sets_its_bit() {
    needs_toolchain!();
    let done = run("project_hook_clear_many", &many(&[9]));
    assert_eq!(done.pending, with_bits([0; PENDING_LEN], 16, &[9]));
}

#[test]
fn the_clear_of_several_projects_sets_each_bit_and_keeps_the_bits_there() {
    needs_toolchain!();
    let mut e = many(&[3, 64, 127, 3]);
    e.pending = with_bits([0; PENDING_LEN], 16, &[0]);
    let done = run("project_hook_clear_many", &e);
    assert_eq!(
        done.pending,
        with_bits([0; PENDING_LEN], 16, &[0, 3, 64, 127])
    );
}

#[test]
fn the_clear_of_128_projects_sets_every_bit() {
    needs_toolchain!();
    let all: Vec<u32> = (0..128).collect();
    let done = run("project_hook_clear_many", &many(&all));
    let mut want = [0u8; PENDING_LEN];
    want[16..32].fill(0xff);
    assert_eq!(done.pending, want);
}

/// A slot above 127 is no project: it is skipped and the others of the vector are recorded.
#[test]
fn a_slot_above_127_in_the_vector_is_skipped_and_the_others_are_recorded() {
    needs_toolchain!();
    let done = run("project_hook_clear_many", &many(&[5, 128, 0xffff_ffff, 6]));
    assert_eq!(done.pending, with_bits([0; PENDING_LEN], 16, &[5, 6]));
}

/// A vector that ends before it begins, or at it, is left alone.
#[test]
fn a_vector_that_ends_before_it_begins_is_left_alone() {
    needs_toolchain!();
    let before = many_range(&[1, 2, 3], VECTOR + 12, VECTOR);
    assert_eq!(
        run("project_hook_clear_many", &before).pending,
        [0; PENDING_LEN]
    );
    let one_before = many_range(&[1, 2, 3], VECTOR + 4, VECTOR);
    assert_eq!(
        run("project_hook_clear_many", &one_before).pending,
        [0; PENDING_LEN]
    );
    let nothing = many_range(&[1], VECTOR, VECTOR);
    assert_eq!(
        run("project_hook_clear_many", &nothing).pending,
        [0; PENDING_LEN]
    );
}

/// At most 129 entries are read: 129 are, 130 (a vector of another kind) are not, and neither is one far longer.
#[test]
fn a_vector_of_more_than_129_entries_is_left_alone() {
    needs_toolchain!();
    let entries = |n: u32| (0..n).map(|i| i % 128).collect::<Vec<u32>>();
    let done = run("project_hook_clear_many", &many(&entries(129)));
    let mut all = [0u8; PENDING_LEN];
    all[16..32].fill(0xff);
    assert_eq!(done.pending, all, "129 entries are read");
    for n in [130u32, 200] {
        let done = run("project_hook_clear_many", &many(&entries(n)));
        assert_eq!(done.pending, [0; PENDING_LEN], "{n} entries");
    }
}

/// The paste is recorded when the copy reached the card write (the low byte of D0 is not 0) and the destination (D6) is 0 to 127.
#[test]
fn a_paste_is_recorded_when_the_copy_reached_the_card_write() {
    needs_toolchain!();
    for (d0, d6, recorded) in [
        (1u32, 0u32, true),
        (0x80, 127, true),
        (0, 4, false),
        (0x100, 4, false),
        (1, 128, false),
        (1, 0xffff_ffff, false),
    ] {
        let done = run("project_hook_paste", &Entry::new().d(0, d0).d(6, d6));
        let want = if recorded {
            with_bits([0; PENDING_LEN], 32, &[d6])
        } else {
            [0; PENDING_LEN]
        };
        assert_eq!(done.pending, want, "d0 {d0:#x}, d6 {d6}");
    }
}
