//! `core/platform` UI loop hook (runtime/platform/platform, `dkrt_loop_hook`): the consumer seam for the events of the type 0x80, the committed object on the ColdFire core.
//!
//! - the hook runs the runtime's tick once, pops with the queue the caller pushed, and returns the event in D0 as the stock pop would;
//! - with a consumer row, every event of the type 0x80 goes to the consumer and the next one is popped, so the loop sees the first event of another type: in order, none skipped, the consumer
//!   called once for each;
//! - with no consumer row the event of the type 0x80 is returned as it is (the firmware skips it);
//! - the registers the loop keeps (D2 .. D7, A2 .. A6) come back as they were, and the stack as the caller left it.

mod common;

use coldfire::{Bus, Cpu};
use common::Ram;
use patchkit::link;
use std::collections::BTreeMap;

const BASE: u64 = 0x1000;
const STACK: u32 = 0xf000;
const RETURN: u32 = 0xf100;
const QUEUE: u32 = 0x0004_0000;
/// Stand-ins: the runtime's tick (counts at `TICKS`), the stock pop (scripted: the next record of `SCRIPT`, the queue it got at `POPPED_QUEUE`, the calls at `POP_COUNT`) and the consumer
/// (appends its record to `LOG`, counts at `CALLS`).
const TICK: u32 = 0x8000;
const POP: u32 = 0x8040;
const CONSUMER: u32 = 0x8080;
const TICKS: u32 = 0xa000;
const POP_COUNT: u32 = 0xa010;
const POPPED_QUEUE: u32 = 0xa014;
const CALLS: u32 = 0xa030;
const ROWS: u32 = 0x6300;
const SCRIPT: u32 = 0x6000;
const LOG: u32 = 0x6100;
const FIRMWARE_EVENT: u32 = 0x6200;
const DROPPED_A: u32 = 0x6210;
const DROPPED_B: u32 = 0x6220;

/// `addq.l #1,TICKS; rts`.
const TICK_CODE: [u16; 4] = [0x52b9, 0x0000, 0xa000, 0x4e75];
/// `move.l POP_COUNT,d0; addq.l #1,POP_COUNT; lsl.l #2,d0; movea.l d0,a0; move.l 4(sp),d1; move.l d1,POPPED_QUEUE; move.l SCRIPT(a0),d0; rts`.
const POP_CODE: [u16; 17] = [
    0x2039, 0x0000, 0xa010, 0x52b9, 0x0000, 0xa010, 0xe588, 0x2040, 0x222f, 0x0004, 0x23c1, 0x0000,
    0xa014, 0x2028, 0x6000, 0x4e75, 0x4e71,
];
/// `move.l 4(sp),d0; move.l CALLS,d1; lsl.l #2,d1; movea.l d1,a0; move.l d0,LOG(a0); addq.l #1,CALLS; rts`.
const CONSUMER_CODE: [u16; 16] = [
    0x202f, 0x0004, 0x2239, 0x0000, 0xa030, 0xe589, 0x2041, 0x2140, 0x6100, 0x52b9, 0x0000, 0xa030,
    0x4e75, 0x4e71, 0x4e71, 0x4e71,
];

struct Rig {
    ram: Ram,
    hook: u32,
}

impl Rig {
    /// The platform object linked with a consumer row (`consumers` 1) or none (0), and the scripted events.
    fn new(consumers: u64, script: &[u32]) -> Rig {
        let lib = common::library::committed_repo();
        let m = lib
            .get("core/platform")
            .expect("core/platform is in the library");
        let dko = &m.objects[m
            .manifest
            .object
            .iter()
            .position(|o| o.path.contains("platform"))
            .unwrap()];
        let mut externs: BTreeMap<String, u64> = BTreeMap::new();
        for name in [
            "dkrt_boot",
            "dkrt_boot_next",
            "dkrt_dev",
            "dkrt_exc",
            "dkrt_midi_next",
            "dkrt_midi_ret",
            "dkrt_midi_rx",
            "dkrt_new_exit",
            "dkrt_new_next",
            "exc_hook_lit",
        ] {
            externs.insert(name.to_string(), 0x7000);
        }
        externs.insert("dkrt_tick".to_string(), TICK as u64);
        externs.insert("fw_queue_pop".to_string(), POP as u64);
        externs.insert("ui_consumer_rows".to_string(), ROWS as u64);
        externs.insert("ui_consumer_count".to_string(), consumers);
        let linked = link::link(dko, BASE, &externs).unwrap();
        let mut ram = Ram(vec![0; 0x1_0000]);
        ram.0[BASE as usize..BASE as usize + linked.image.len()].copy_from_slice(&linked.image);
        for (at, code) in [
            (TICK, &TICK_CODE[..]),
            (POP, &POP_CODE[..]),
            (CONSUMER, &CONSUMER_CODE[..]),
        ] {
            for (i, w) in code.iter().enumerate() {
                ram.write16(at + 2 * i as u32, *w).unwrap();
            }
        }
        ram.write32(ROWS, CONSUMER).unwrap();
        for (i, event) in script.iter().enumerate() {
            ram.write32(SCRIPT + 4 * i as u32, *event).unwrap();
        }
        ram.write8(FIRMWARE_EVENT, 0x03).unwrap();
        ram.write8(DROPPED_A, 0x80).unwrap();
        ram.write8(DROPPED_B, 0x80).unwrap();
        Rig {
            ram,
            hook: linked.symbols["dkrt_loop_hook"] as u32,
        }
    }

    /// One call of the hook as the loop makes it (the queue pushed, `jsr`): the event it returns.
    fn pass(&mut self) -> u32 {
        let mut cpu = Cpu::new();
        cpu.pc = self.hook;
        cpu.sr = 0x2000;
        let sp = STACK - 8;
        cpu.a[7] = sp;
        self.ram.write32(sp, RETURN).unwrap();
        self.ram.write32(sp + 4, QUEUE).unwrap();
        for r in 2..8 {
            cpu.d[r] = 0xd0d0_0000 + r as u32;
        }
        for r in 2..7 {
            cpu.a[r] = 0xa0a0_0000 + r as u32;
        }
        let mut steps = 0;
        while cpu.pc != RETURN {
            cpu.step(&mut self.ram).unwrap();
            assert_eq!(cpu.last_exception, None, "exception at {:#x}", cpu.pc);
            steps += 1;
            assert!(steps < 20_000, "the hook does not end");
        }
        assert_eq!(cpu.a[7], sp + 4, "the stack is as the caller left it");
        for r in 2..8 {
            assert_eq!(cpu.d[r], 0xd0d0_0000 + r as u32, "d{r} is kept");
        }
        for r in 2..7 {
            assert_eq!(cpu.a[r], 0xa0a0_0000 + r as u32, "a{r} is kept");
        }
        cpu.d[0]
    }

    fn word(&mut self, at: u32) -> u32 {
        self.ram.read32(at).unwrap()
    }
}

#[test]
fn a_firmware_event_is_returned_after_one_tick_and_one_pop_of_the_callers_queue() {
    let mut rig = Rig::new(1, &[FIRMWARE_EVENT]);
    assert_eq!(rig.pass(), FIRMWARE_EVENT);
    assert_eq!(rig.word(TICKS), 1);
    assert_eq!(rig.word(POP_COUNT), 1);
    assert_eq!(rig.word(POPPED_QUEUE), QUEUE);
    assert_eq!(rig.word(CALLS), 0);
}

#[test]
fn events_of_the_type_0x80_go_to_the_consumer_in_order_and_the_loop_gets_the_next_event() {
    let mut rig = Rig::new(1, &[DROPPED_A, DROPPED_B, FIRMWARE_EVENT]);
    assert_eq!(rig.pass(), FIRMWARE_EVENT);
    assert_eq!(rig.word(TICKS), 1, "one tick for the pass");
    assert_eq!(rig.word(POP_COUNT), 3);
    assert_eq!(rig.word(CALLS), 2);
    assert_eq!([rig.word(LOG), rig.word(LOG + 4)], [DROPPED_A, DROPPED_B]);
    assert_eq!(rig.word(POPPED_QUEUE), QUEUE, "every pop gets the queue");
}

#[test]
fn with_no_consumer_the_event_of_the_type_0x80_is_returned_as_it_is() {
    let mut rig = Rig::new(0, &[DROPPED_A, FIRMWARE_EVENT]);
    assert_eq!(rig.pass(), DROPPED_A);
    assert_eq!(rig.word(CALLS), 0);
    assert_eq!(rig.word(POP_COUNT), 1);
}
