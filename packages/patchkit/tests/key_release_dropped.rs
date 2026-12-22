//! `core/input` dropped key releases (runtime/platform/input, finding 220): the stub in the button decoder's swallow branch and the store behind it, the committed objects on the ColdFire core.
//!
//! - the stub reads the registers the decoder holds at the site (D0 the flags word, D4 the bit index, A2 the key table of the channel, A4 the push, the timer word at 0x38(SP)) and pushes one
//!   record on the queue of the UI loop: the type 0x80, the key code the decoder would have stored, the flags and the time;
//! - it leaves every register the decoder still reads as it found it (D1, D2 .. D7, A1 .. A6) and the stack as the site had it, and jumps to the tail of the site (the displaced instructions);
//! - with all sixteen slots in use it pushes nothing, counts the lost release and still reaches the tail;
//! - the consumer (`key_dropped_take`) frees the slot of a record it is given once, and ignores a pointer that is not one of its slots;
//! - the counters are published by `input_keys_info` (version 3).

mod common;

use coldfire::{Bus, Cpu};
use common::Ram;
use patchkit::devdata;
use patchkit::dko::Dko;
use patchkit::link;
use patchkit::module::Library;
use std::collections::BTreeMap;

const MODULE: &str = "core/input";
const BASE: u64 = 0x1000;
/// The tail of the site: a run ends when the pc gets here.
const TAIL: u32 = 0x7000;
const STACK: u32 = 0xf000;
/// The firmware's queue push, a stand-in: it counts its calls at `PUSHED`, keeps the queue at `PUSHED + 4` and the item at `PUSHED + 8`.
const PUSH: u32 = 0x8000;
const PUSHED: u32 = 0xa000;
/// The runtime's `dk_log_event`, a stand-in that returns at once (the capture logs a full store).
const LOG: u32 = 0x8100;
/// The literal of the UI loop's `pea <queue>` and the queue it holds.
const QUEUE_LIT: u32 = 0xa100;
const QUEUE: u32 = 0x0004_0000;
/// The key table of a channel: the code of bit `n` is at `TABLE + 4 n`.
const TABLE: u32 = 0xb000;
const SLOTS: u32 = 16;

/// `move.l 8(sp),d0; move.l d0,PUSHED+8; move.l 4(sp),d0; move.l d0,PUSHED+4; addq.l #1,PUSHED; rts`.
const PUSH_CODE: [u16; 15] = [
    0x202f, 0x0008, 0x23c0, 0x0000, 0xa008, 0x202f, 0x0004, 0x23c0, 0x0000, 0xa004, 0x52b9, 0x0000,
    0xa000, 0x4e75, 0x4e71,
];

struct Rig {
    ram: Ram,
    l: link::Linked,
}

impl Rig {
    fn new(lib: &Library, dev: &str) -> Option<Rig> {
        let m = lib.get(MODULE).expect("core/input is in the library");
        let object = |name: &str| -> Option<&Dko> {
            m.manifest
                .object
                .iter()
                .zip(&m.objects)
                .find(|(o, _)| {
                    o.path.contains(name)
                        && (o.devices.is_empty() || o.devices.iter().any(|d| d == dev))
                })
                .map(|(_, dko)| dko)
        };
        let (capture, stub) = (object("key-capture")?, object("key-release")?);
        let log = BTreeMap::from([("dk_log_event".to_string(), LOG as u64)]);
        let capture = link::link(capture, BASE, &log).unwrap();
        let stub_base =
            (BASE + capture.image.len() as u64 + capture.bss_size).next_multiple_of(0x100);
        let mut externs: BTreeMap<String, u64> = capture.symbols.clone();
        externs.extend(log);
        externs.insert("input_release_tail".to_string(), TAIL as u64);
        externs.insert("input_queue_lit".to_string(), QUEUE_LIT as u64);
        let stub = link::link(stub, stub_base, &externs).unwrap();
        let mut l = capture;
        l.symbols.extend(stub.symbols.clone());
        let mut ram = Ram(vec![0; 0x1_0000]);
        ram.0[BASE as usize..BASE as usize + l.image.len()].copy_from_slice(&l.image);
        ram.0[stub_base as usize..stub_base as usize + stub.image.len()]
            .copy_from_slice(&stub.image);
        for (i, w) in PUSH_CODE.iter().enumerate() {
            ram.write16(PUSH + 2 * i as u32, *w).unwrap();
        }
        ram.write16(LOG, 0x4e75).unwrap();
        ram.write32(QUEUE_LIT, QUEUE).unwrap();
        for bit in 0..8 {
            ram.write32(TABLE + 4 * bit, 0x40 + bit).unwrap();
        }
        Some(Rig { ram, l })
    }

    fn sym(&self, name: &str) -> u32 {
        self.l.symbols[name] as u32
    }

    /// The stub as the decoder reaches it: D0 = `flags`, D4 = `bit`, A2 = the key table, A4 = the push, `time` at 0x38(SP), the other registers canaries. Runs to the tail and checks what the
    /// decoder still reads.
    fn release(&mut self, flags: u32, bit: u32, time: u32) {
        let mut cpu = Cpu::new();
        cpu.pc = self.sym("input_release_hook");
        cpu.sr = 0x2300;
        let sp = STACK;
        cpu.a[7] = sp;
        self.ram.write32(sp + 0x38, time).unwrap();
        for r in 0..8 {
            cpu.d[r] = 0xd0d0_0000 + r as u32;
        }
        for r in 0..7 {
            cpu.a[r] = 0xa0a0_0000 + r as u32;
        }
        cpu.d[0] = flags;
        cpu.d[4] = bit;
        cpu.a[2] = TABLE;
        cpu.a[4] = PUSH;
        let mut steps = 0;
        while cpu.pc != TAIL {
            cpu.step(&mut self.ram).unwrap();
            assert_eq!(cpu.last_exception, None, "exception at {:#x}", cpu.pc);
            steps += 1;
            assert!(steps < 20_000, "the stub does not end");
        }
        assert_eq!(cpu.a[7], sp, "the tail gets the stack as the site had it");
        assert_eq!(cpu.d[1], 0xd0d0_0001, "d1 is kept");
        assert_eq!(cpu.a[1], 0xa0a0_0001, "a1 is kept");
        for r in [2, 3, 4, 5, 6] {
            let want = if r == 4 { bit } else { 0xd0d0_0000 + r as u32 };
            assert_eq!(cpu.d[r], want, "d{r} is kept");
        }
        assert_eq!(cpu.d[7], 0xd0d0_0007, "d7 is kept");
        for r in [2, 3, 5, 6] {
            let want = match r {
                2 => TABLE,
                _ => 0xa0a0_0000 + r as u32,
            };
            assert_eq!(cpu.a[r], want, "a{r} is kept");
        }
        assert_eq!(cpu.a[4], PUSH, "a4 is kept");
    }

    fn pushes(&mut self) -> u32 {
        self.ram.read32(PUSHED).unwrap()
    }

    /// The (queue, item) of the last push.
    fn last_push(&mut self) -> (u32, u32) {
        (
            self.ram.read32(PUSHED + 4).unwrap(),
            self.ram.read32(PUSHED + 8).unwrap(),
        )
    }

    /// The type, key, flags and time of the record at `item`.
    fn record(&mut self, item: u32) -> (u8, u32, u32, u32) {
        (
            self.ram.read8(item).unwrap(),
            self.ram.read32(item + 4).unwrap(),
            self.ram.read32(item + 8).unwrap(),
            self.ram.read32(item + 12).unwrap(),
        )
    }

    /// The word `n` of the published counters of the dropped releases (lost, delivered).
    fn dropped_counter(&mut self, n: u32) -> u32 {
        let info = self.sym("input_keys_info");
        let table = self.ram.read32(info + 4 * 13).unwrap();
        self.ram.read32(table + 4 * n).unwrap()
    }

    /// The consumer of the UI loop with `record`.
    fn take(&mut self, record: u32) {
        let mut cpu = Cpu::new();
        cpu.pc = self.sym("key_dropped_take");
        cpu.sr = 0x2000;
        let sp = STACK - 8;
        cpu.a[7] = sp;
        self.ram.write32(sp, 0xf100).unwrap();
        self.ram.write32(sp + 4, record).unwrap();
        let mut steps = 0;
        while cpu.pc != 0xf100 {
            cpu.step(&mut self.ram).unwrap();
            assert_eq!(cpu.last_exception, None, "exception at {:#x}", cpu.pc);
            steps += 1;
            assert!(steps < 20_000, "the consumer does not end");
        }
    }
}

fn rigs() -> Vec<(String, Rig)> {
    let lib = common::library::committed_repo();
    let rigs: Vec<(String, Rig)> = devdata::all()
        .iter()
        .filter_map(|d| Rig::new(&lib, &d.short).map(|r| (d.short.clone(), r)))
        .collect();
    assert!(!rigs.is_empty(), "a device has the key objects");
    rigs
}

#[test]
fn a_swallowed_release_queues_one_record_of_type_0x80_with_the_key_flags_and_time() {
    for (dev, mut rig) in rigs() {
        rig.release(0x12, 2, 0x1234_5678);
        assert_eq!(rig.pushes(), 1, "{dev}");
        let (queue, item) = rig.last_push();
        assert_eq!(queue, QUEUE, "{dev}: the queue of the UI loop");
        assert_eq!(
            rig.record(item),
            (0x80, 0x42, 0x12, 0x1234_5678),
            "{dev}: the key code of bit 2 of the channel"
        );
    }
}

#[test]
fn each_release_gets_a_slot_of_its_own() {
    for (dev, mut rig) in rigs() {
        rig.release(0x10, 0, 1);
        let (_, first) = rig.last_push();
        rig.release(0x12, 1, 2);
        let (_, second) = rig.last_push();
        assert_ne!(first, second, "{dev}");
        assert_eq!(rig.record(first).1, 0x40, "{dev}: the first is intact");
        assert_eq!(rig.record(second).1, 0x41, "{dev}");
    }
}

#[test]
fn with_every_slot_in_use_nothing_is_pushed_and_the_loss_is_counted() {
    for (dev, mut rig) in rigs() {
        for n in 0..SLOTS {
            rig.release(0x10, n % 8, n);
        }
        assert_eq!(rig.pushes(), SLOTS, "{dev}");
        assert_eq!(rig.dropped_counter(0), 0, "{dev}: none lost yet");
        rig.release(0x10, 0, 99);
        assert_eq!(rig.pushes(), SLOTS, "{dev}: no push");
        assert_eq!(rig.dropped_counter(0), 1, "{dev}: lost");
    }
}

#[test]
fn the_consumer_frees_a_slot_once_and_ignores_a_pointer_that_is_not_one() {
    for (dev, mut rig) in rigs() {
        for n in 0..SLOTS {
            rig.release(0x10, 0, n);
        }
        let (_, last) = rig.last_push();
        rig.take(0x9000);
        assert_eq!(rig.dropped_counter(1), 0, "{dev}: a foreign pointer");
        rig.take(last);
        rig.take(last);
        assert_eq!(rig.dropped_counter(1), 1, "{dev}: taken once");
        // the freed slot is the one the next release gets; the others stay in use
        rig.release(0x10, 3, 7);
        assert_eq!(rig.pushes(), SLOTS + 1, "{dev}");
        assert_eq!(rig.last_push().1, last, "{dev}");
        rig.release(0x10, 3, 8);
        assert_eq!(rig.pushes(), SLOTS + 1, "{dev}: full again");
    }
}
