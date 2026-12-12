//! The shared stub of the site relay (`runtime/core/src/cf/relay.s`, the committed object `runtime/core/build/relay.dko.json`) on the ColdFire core: the walk of a site's rows by policy, the
//! actions, and what the stub keeps of the firmware's state. A pool entry's thunk and descriptor and the row cells are written into a flat RAM as `RelayEntry` and `SiteRows` lay them out
//! (`runtime/core/src/rs/src/package/loader/relay/`: the host tests of the core compare the offsets used here with those owners), the rows are small ColdFire routines, and the
//! "site" is the thunk entered with the registers set to canaries.
//!
//! - an empty list continues through the tail with every register, the condition codes and the stack as the site had them;
//! - a single or chain site calls its rows in list order and the first row that answers other than Continue ends the walk: Consumed resumes with the row's `d0`, Retarget goes to the row's
//!   target, Return leaves through the site's return address, any other answer continues through the tail;
//! - an `all` site calls every row, ignores the answers, and still lets a row edit the frame;
//! - a row sees the site's stack at `frame + SITE_STACK` and its cell's `arg`.

mod common;

use coldfire::{Bus, Cpu};
use common::Ram;
use patchkit::dko::Dko;
use patchkit::link;
use patchkit::module::Library;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const STUB: u64 = 0x1000;
const ENTRY: u32 = 0x4000;
const DESC: u32 = ENTRY + 32;
const CELLS: u32 = 0x4800;
const ROWS: u32 = 0x5000;
const LOG: u32 = 0x6000;
const LOGPTR: u32 = 0x6ff0;
/// Where the tail, the resume address and a Retarget go on, and the return address of the site (a function-entry site).
const TAIL: u32 = 0x7000;
const RESUME: u32 = 0x7100;
const TARGET: u32 = 0x7200;
const RETURN: u32 = 0xf100;
const STACK: u32 = 0xf000;
const CCR: u16 = 0x0b;

const SITE_STACK: u32 = 72;
const FRAME_TARGET: u32 = 64;
const POLICY_SINGLE: u32 = 0;
const POLICY_CHAIN: u32 = 1;
const POLICY_ALL: u32 = 2;

/// What a row does besides logging the word `arg` it was called with (the log is the list of the calls).
#[derive(Clone, Copy)]
enum Row {
    /// Answer `answer` and leave the frame alone.
    Answer(u32),
    /// Write `d0` to the frame's d0 and answer `answer`.
    SetD0(u32, u32),
    /// Write `TARGET` to the frame's target word and answer Retarget.
    Retarget,
    /// Log the first word of the site's stack instead of `arg`, and continue.
    LogStack,
}

fn words(code: &[u16]) -> Vec<u8> {
    code.iter().flat_map(|w| w.to_be_bytes()).collect()
}

fn imm(v: u32) -> [u16; 2] {
    [(v >> 16) as u16, v as u16]
}

/// The code of a row: `d0 <- arg` (or the stack word), append it to the log, then the body.
fn code(row: Row) -> Vec<u8> {
    let mut c: Vec<u16> = match row {
        Row::LogStack => vec![0x206f, 0x0004, 0x2028, SITE_STACK as u16], // movea.l 4(sp),a0; move.l 72(a0),d0
        _ => vec![0x202f, 0x0008],                                        // move.l 8(sp),d0
    };
    c.push(0x2079); // movea.l LOGPTR.l,a0
    c.extend(imm(LOGPTR));
    c.push(0x20c0); // move.l d0,(a0)+
    c.push(0x23c8); // move.l a0,LOGPTR.l
    c.extend(imm(LOGPTR));
    match row {
        Row::Answer(a) => {
            c.push(0x203c); // move.l #a,d0
            c.extend(imm(a));
        }
        Row::SetD0(d0, a) => {
            c.extend([0x206f, 0x0004]); // movea.l 4(sp),a0
            c.push(0x20bc); // move.l #d0,(a0)
            c.extend(imm(d0));
            c.push(0x203c);
            c.extend(imm(a));
        }
        Row::Retarget => {
            c.extend([0x206f, 0x0004]);
            c.push(0x203c); // move.l #TARGET,d0
            c.extend(imm(TARGET));
            c.extend([0x2140, FRAME_TARGET as u16]); // move.l d0,64(a0)
            c.push(0x203c);
            c.extend(imm(3));
        }
        Row::LogStack => {
            c.extend([0x7000]); // moveq #0,d0
        }
    }
    c.push(0x4e75);
    words(&c)
}

struct Run {
    cpu: Cpu,
    end: u32,
    log: Vec<u32>,
    steps: u32,
}

struct Rig {
    ram: Ram,
    shared: u32,
}

impl Rig {
    fn new() -> Option<Rig> {
        let lib = Library::scan_repo_or_skip(&root())?;
        let m = lib
            .get("core/runtime")
            .expect("core/runtime is in the library");
        let (_, dko): (_, &Dko) = m
            .manifest
            .object
            .iter()
            .zip(&m.objects)
            .find(|(o, _)| o.path.contains("relay"))
            .expect("the runtime has the relay object");
        let l = link::link(dko, STUB, &BTreeMap::new()).unwrap();
        let mut ram = Ram(vec![0; 0x1_0000]);
        ram.0[STUB as usize..STUB as usize + l.image.len()].copy_from_slice(&l.image);
        Some(Rig {
            ram,
            shared: l.symbols["relay_shared"] as u32,
        })
    }

    /// Lay out the entry (thunk and descriptor) and the rows: `rows` in list order, each with its `arg` (its index plus one).
    fn setup(&mut self, policy: u32, rows: &[Row]) {
        let thunk = [
            words(&[0x4fef, 0xfffc, 0x48d7, 0x0100, 0x41f9]),
            DESC.to_be_bytes().to_vec(),
            0x4ef9u16.to_be_bytes().to_vec(),
            self.shared.to_be_bytes().to_vec(),
        ]
        .concat();
        self.ram.0[ENTRY as usize..ENTRY as usize + thunk.len()].copy_from_slice(&thunk);
        let head = if rows.is_empty() { 0 } else { CELLS };
        for (at, v) in [(0, head), (4, policy), (8, TAIL), (12, RESUME)] {
            self.ram.write32(DESC + at, v).unwrap();
        }
        for (i, row) in rows.iter().enumerate() {
            let (cell, at) = (CELLS + 16 * i as u32, ROWS + 0x40 * i as u32);
            let next = if i + 1 < rows.len() { cell + 16 } else { 0 };
            for (off, v) in [(0, next), (4, at), (8, i as u32 + 1), (12, i as u32 + 1)] {
                self.ram.write32(cell + off, v).unwrap();
            }
            let code = code(*row);
            self.ram.0[at as usize..at as usize + code.len()].copy_from_slice(&code);
        }
        self.ram.write32(LOGPTR, LOG).unwrap();
    }

    /// The site: the thunk entered with canaries in every register, the condition codes `CCR` and the return address at the stack pointer, until the pc is one of the places the stub can end.
    fn run(&mut self) -> Run {
        let mut cpu = Cpu::new();
        cpu.pc = ENTRY;
        cpu.sr = 0x2000 | CCR;
        cpu.a[7] = STACK;
        self.ram.write32(STACK, RETURN).unwrap();
        for r in 0..8 {
            cpu.d[r] = 0xd0d0_0000 + r as u32;
        }
        for r in 0..7 {
            cpu.a[r] = 0xa0a0_0000 + r as u32;
        }
        let mut steps = 0;
        while ![TAIL, RESUME, TARGET, RETURN].contains(&cpu.pc) {
            cpu.step(&mut self.ram).unwrap();
            assert_eq!(cpu.last_exception, None, "exception at {:#x}", cpu.pc);
            steps += 1;
            assert!(steps < 5000, "the call does not end");
        }
        let end = self.ram.read32(LOGPTR).unwrap();
        let log = (LOG..end)
            .step_by(4)
            .map(|a| self.ram.read32(a).unwrap())
            .collect();
        Run {
            end: cpu.pc,
            cpu,
            log,
            steps,
        }
    }
}

/// Every register but d0 as the site had it, the condition codes, and a stack pointer where the site had it (`sp`).
fn assert_site_state(r: &Run, sp: u32, d0: u32) {
    assert_eq!(r.cpu.d[0], d0, "d0");
    for i in 1..8 {
        assert_eq!(r.cpu.d[i], 0xd0d0_0000 + i as u32, "d{i}");
    }
    for i in 0..7 {
        assert_eq!(r.cpu.a[i], 0xa0a0_0000 + i as u32, "a{i}");
    }
    assert_eq!(r.cpu.sr & 0xff, CCR, "the condition codes");
    assert_eq!(r.cpu.a[7], sp, "the stack pointer");
}

fn rig() -> Option<Rig> {
    Rig::new()
}

#[test]
fn an_empty_list_continues_through_the_tail_with_the_site_as_it_was() {
    let Some(mut rig) = rig() else { return };
    for policy in [POLICY_SINGLE, POLICY_CHAIN, POLICY_ALL] {
        rig.setup(policy, &[]);
        let r = rig.run();
        assert_eq!((r.end, r.log.len()), (TAIL, 0), "policy {policy}");
        assert_site_state(&r, STACK, 0xd0d0_0000);
    }
}

#[test]
fn one_owner_is_a_list_of_one_called_with_its_arg_and_a_continue_runs_the_tail() {
    let Some(mut rig) = rig() else { return };
    for policy in [POLICY_SINGLE, POLICY_CHAIN, POLICY_ALL] {
        rig.setup(policy, &[Row::Answer(0)]);
        let r = rig.run();
        assert_eq!(
            (r.end, r.log.as_slice()),
            (TAIL, &[1][..]),
            "policy {policy}"
        );
        assert_site_state(&r, STACK, 0xd0d0_0000);
    }
}

#[test]
fn a_row_sees_the_sites_stack_at_the_frame_plus_site_stack() {
    let Some(mut rig) = rig() else { return };
    rig.setup(POLICY_SINGLE, &[Row::LogStack]);
    let r = rig.run();
    assert_eq!(
        r.log,
        [RETURN],
        "the first word of the site's stack is its return address"
    );
    assert_eq!(r.end, TAIL);
}

#[test]
fn a_chain_calls_the_rows_in_order_and_the_first_non_continue_ends_the_walk() {
    let Some(mut rig) = rig() else { return };
    // continue, continue, continue: all run, the tail follows
    rig.setup(
        POLICY_CHAIN,
        &[Row::Answer(0), Row::Answer(0), Row::Answer(0)],
    );
    let r = rig.run();
    assert_eq!((r.end, r.log.as_slice()), (TAIL, &[1, 2, 3][..]));
    assert_site_state(&r, STACK, 0xd0d0_0000);
    // the second consumes with d0 = 0x77: the third is not called, the firmware resumes with the row's d0
    rig.setup(
        POLICY_CHAIN,
        &[Row::Answer(0), Row::SetD0(0x77, 2), Row::Answer(0)],
    );
    let r = rig.run();
    assert_eq!((r.end, r.log.as_slice()), (RESUME, &[1, 2][..]));
    assert_site_state(&r, STACK, 0x77);
    // an answer that is no action ends the walk and the tail runs
    rig.setup(POLICY_CHAIN, &[Row::Answer(9), Row::Answer(0)]);
    let r = rig.run();
    assert_eq!((r.end, r.log.as_slice()), (TAIL, &[1][..]));
    assert_site_state(&r, STACK, 0xd0d0_0000);
}

#[test]
fn a_single_site_applies_its_rows_answer() {
    let Some(mut rig) = rig() else { return };
    rig.setup(POLICY_SINGLE, &[Row::SetD0(0x55, 2)]);
    let r = rig.run();
    assert_eq!((r.end, r.log.as_slice()), (RESUME, &[1][..]));
    assert_site_state(&r, STACK, 0x55);
}

#[test]
fn a_retarget_goes_to_the_rows_target_with_the_registers_restored() {
    let Some(mut rig) = rig() else { return };
    rig.setup(
        POLICY_CHAIN,
        &[Row::Answer(0), Row::Retarget, Row::Answer(0)],
    );
    let r = rig.run();
    assert_eq!((r.end, r.log.as_slice()), (TARGET, &[1, 2][..]));
    assert_site_state(&r, STACK, 0xd0d0_0000);
}

#[test]
fn a_return_leaves_through_the_sites_return_address_with_the_rows_d0() {
    let Some(mut rig) = rig() else { return };
    rig.setup(POLICY_CHAIN, &[Row::SetD0(0x1234, 1), Row::Answer(0)]);
    let r = rig.run();
    assert_eq!((r.end, r.log.as_slice()), (RETURN, &[1][..]));
    assert_site_state(&r, STACK + 4, 0x1234);
}

#[test]
fn an_all_site_calls_every_row_ignores_the_answers_and_keeps_the_edits_of_the_frame() {
    let Some(mut rig) = rig() else { return };
    // consumed (with d0 = 0x77), retarget, return, an unknown answer: none ends the walk, the tail follows with the edited d0
    rig.setup(
        POLICY_ALL,
        &[
            Row::SetD0(0x77, 2),
            Row::Retarget,
            Row::SetD0(0x88, 1),
            Row::Answer(9),
            Row::Answer(0),
        ],
    );
    let r = rig.run();
    assert_eq!((r.end, r.log.as_slice()), (TAIL, &[1, 2, 3, 4, 5][..]));
    assert_site_state(&r, STACK, 0x88);
}

/// Instructions from the thunk to the end for one owner (the stub's own path: the row's body is the three instructions of an answer). The number is printed for the PR.
#[test]
fn the_instructions_of_one_call_with_one_owner() {
    let Some(mut rig) = rig() else { return };
    rig.setup(POLICY_SINGLE, &[Row::SetD0(0, 2)]);
    let r = rig.run();
    let body = 8; // the instructions of a `SetD0` row: move, movea, move, move, movea, move, move, rts
    eprintln!(
        "relay stub: {} instructions to RESUME for one owner, {} of them the row",
        r.steps, body
    );
    assert!(r.steps < 200, "{} instructions", r.steps);
}
