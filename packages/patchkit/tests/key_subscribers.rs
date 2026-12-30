//! `core/input` key subscribers (runtime/platform/input): the key walker's hook and the subscriber table of the committed object on the ColdFire core, for every device whose
//! object list has it (the devices that have the walker).
//!
//! - words 0 and 1 of `input_keys_info` are the magic and version of `keys_info.rs`;
//! - the entries of `input_keys_info` (words 3 and 4) are the two calls, which the subscribing tests below call through the table;
//! - the hook in a nonzero interrupt mask passes to the tail with no subscriber called;
//! - the hook with no subscriber jumps to the tail of the site with the stack as the entry had it and D0, D1, A0 and A1 intact (the stock code reads them);
//! - a subscriber is called with the walker's `vc` and `ev`; one that answers nonzero on a new down claims the key: the hook returns 1 to the caller and the tail is never reached, and the
//!   key's release is consumed too (the capture table, `keys/src/key_capture.rs`);
//! - one that answers 0 lets the event reach the tail, intact again; an unsubscribed one is not called, and the release of a key it claimed is consumed once;
//! - the seams of core/ui (`key_route_set`, `key_new_down`, `key_claim`, `key_unwind`, called through the table) take the integers in their order and leave the entry, the counters and the route's
//!   arguments as the rules say;
//! - an event skipped under a masked interrupt level is counted in the first word of `key_capture_state` (the `masked` counter).

mod common;

use coldfire::{Bus, Cpu};
use common::Ram;
use patchkit::devdata;
use patchkit::dko::Dko;
use patchkit::link;
use patchkit::module::Library;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const MODULE: &str = "core/input";

const BASE: u64 = 0x1000;
/// The tail of the site: the test ends a run when the pc gets here (the stock walker would continue).
const TAIL: u32 = 0x7000;
const STACK: u32 = 0xf000;
/// The return address of the caller of the walker.
const RETURN: u32 = 0xf100;
/// A subscriber at `CONSUMER` answers 1 for the arguments `VC` and `EV` and 0 otherwise.
const CONSUMER: u32 = 0x8000;
const VC: u32 = 0xaaaa_5555;
/// The events (`KeyEvent`: the key code at +0xc, the flags at +0x10; bit 0 of the flags is a press). A subscriber at `CONSUMER` answers 1 for `EV`.
const EV: u32 = 0x9000;
/// A press of another key, and the release of the key of `EV`.
const EV_OTHER: u32 = 0x9020;
const EV_UP: u32 = 0x9040;
/// A subscriber that answers 0 always.
const PASSER: u32 = 0x8040;
/// The route of core/ui: it counts its calls at `ROUTED` and stores its three arguments at `ROUTED + 4`.
const ROUTE: u32 = 0x8080;
const ROUTED: u32 = 0xa000;
/// The cookie of a module view (core/input keeps it whole).
const COOKIE: u32 = 0x0001_0203;

/// `move.l 4(sp),d0; cmpi.l #VC,d0; bne fail; move.l 8(sp),d0; cmpi.l #EV,d0; bne fail; moveq #1,d0; rts; fail: moveq #0,d0; rts`.
const CONSUMER_CODE: [u16; 16] = [
    0x202f, 0x0004, 0x0c80, 0xaaaa, 0x5555, 0x6610, 0x202f, 0x0008, 0x0c80, 0x0000, 0x9000, 0x6604,
    0x7001, 0x4e75, 0x7000, 0x4e75,
];
/// `moveq #0,d0; rts`.
const PASSER_CODE: [u16; 2] = [0x7000, 0x4e75];

/// `addq.l #1,ROUTED; move.l 4(sp),d0; move.l d0,ROUTED+4; move.l 8(sp),d0; move.l d0,ROUTED+8; move.l 12(sp),d0; move.l d0,ROUTED+12; moveq #0,d0; rts`.
const ROUTE_CODE: [u16; 20] = [
    0x52b9, 0x0000, 0xa000, 0x202f, 0x0004, 0x23c0, 0x0000, 0xa004, 0x202f, 0x0008, 0x23c0, 0x0000,
    0xa008, 0x202f, 0x000c, 0x23c0, 0x0000, 0xa00c, 0x7000, 0x4e75,
];

/// Where a run ended.
#[derive(Debug, PartialEq, Eq)]
enum End {
    /// The hook returned to the caller of the walker.
    Returned,
    /// The hook jumped to the tail of the site.
    Tail,
}

struct Rig {
    ram: Ram,
    l: link::Linked,
}

impl Rig {
    /// The rig of the device's key objects (the Rust capture and the assembly hook), or none when the device has none (no key walker).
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
        let (capture, hook) = (object("key-capture")?, object("key-walk")?);
        // the capture's full-store log is the runtime's `dk_log_event`; these walks never fill the store, so only its address is bound
        let log = BTreeMap::from([("dk_log_event".to_string(), 0x8100u64)]);
        let capture = link::link(capture, BASE, &log).unwrap();
        // the hook is placed behind the capture and sees its exports by name, as the image link gives them
        let hook_base =
            (BASE + capture.image.len() as u64 + capture.bss_size).next_multiple_of(0x100);
        let mut externs: BTreeMap<String, u64> = capture.symbols.clone();
        externs.insert("input_key_tail".to_string(), TAIL as u64);
        let hook = link::link(hook, hook_base, &externs).unwrap();
        let mut l = capture;
        l.symbols.extend(hook.symbols.clone());
        let mut ram = Ram(vec![0; 0x1_0000]);
        ram.0[BASE as usize..BASE as usize + l.image.len()].copy_from_slice(&l.image);
        ram.0[hook_base as usize..hook_base as usize + hook.image.len()]
            .copy_from_slice(&hook.image);
        for (ev, code, flags) in [(EV, 5, 1), (EV_OTHER, 6, 1), (EV_UP, 5, 0x10)] {
            ram.write32(ev + 0xc, code).unwrap();
            ram.write32(ev + 0x10, flags).unwrap();
        }
        for (at, code) in [
            (CONSUMER, &CONSUMER_CODE[..]),
            (PASSER, &PASSER_CODE[..]),
            (ROUTE, &ROUTE_CODE[..]),
        ] {
            for (i, w) in code.iter().enumerate() {
                ram.write16(at + 2 * i as u32, *w).unwrap();
            }
        }
        Some(Rig { ram, l })
    }

    fn sym(&self, name: &str) -> u32 {
        self.l.symbols[name] as u32
    }

    /// Runs `entry` with `args` on the stack (the first at 4(SP)), the registers set to canaries, until the pc is `RETURN` or `TAIL`. The stack is as the entry had it at either end
    /// (`RETURN` popped by an `rts`); D2 .. D7 hold their canaries, and with `live` (the hook) D1, A0 and A1 do too.
    fn run(&mut self, entry: u32, args: &[u32], live: bool, sr: u16) -> (Cpu, End) {
        let mut cpu = Cpu::new();
        cpu.pc = entry;
        cpu.sr = sr;
        let sp = STACK - 4 * args.len() as u32 - 4;
        cpu.a[7] = sp;
        self.ram.write32(sp, RETURN).unwrap();
        for (i, a) in args.iter().enumerate() {
            self.ram.write32(sp + 4 + 4 * i as u32, *a).unwrap();
        }
        for r in 0..8 {
            cpu.d[r] = 0xd0d0_0000 + r as u32;
        }
        for r in 0..7 {
            cpu.a[r] = 0xa0a0_0000 + r as u32;
        }
        let mut steps = 0;
        let end = loop {
            if cpu.pc == RETURN {
                assert_eq!(
                    cpu.a[7],
                    sp + 4,
                    "a return leaves the stack as the caller had it"
                );
                break End::Returned;
            }
            if cpu.pc == TAIL {
                assert_eq!(cpu.a[7], sp, "the tail gets the stack as the entry had it");
                break End::Tail;
            }
            cpu.step(&mut self.ram).unwrap();
            assert_eq!(cpu.last_exception, None, "exception at {:#x}", cpu.pc);
            steps += 1;
            assert!(steps < 20_000, "the call does not end");
        };
        // the registers of the compiled-code convention that the caller keeps: D2 .. D7 (the walker's own `movem` saves them)
        for r in 2..8 {
            assert_eq!(cpu.d[r], 0xd0d0_0000 + r as u32, "d{r} is kept");
        }
        if live {
            // the stock walker reads D1, A0 and A1 (and D0) at its entry: the hook gives them back as it found them
            assert_eq!(cpu.d[1], 0xd0d0_0001, "d1 is kept");
            assert_eq!(
                (cpu.a[0], cpu.a[1]),
                (0xa0a0_0000, 0xa0a0_0001),
                "a0 and a1 are kept"
            );
        }
        (cpu, end)
    }

    fn subscribe(&mut self, f: u32) -> i32 {
        let entry = self.ram.read32(self.sym("input_keys_info") + 12).unwrap();
        self.run(entry, &[f], false, 0x2000).0.d[0] as i32
    }

    fn unsubscribe(&mut self, f: u32) -> i32 {
        let entry = self.ram.read32(self.sym("input_keys_info") + 16).unwrap();
        self.run(entry, &[f], false, 0x2000).0.d[0] as i32
    }

    /// The word `n` of `input_keys_info`.
    fn info_word(&mut self, n: u32) -> u32 {
        self.ram
            .read32(self.sym("input_keys_info") + 4 * n)
            .unwrap()
    }

    /// A call of the table (word `n`) with `args`: its result.
    fn call(&mut self, n: u32, args: &[u32]) -> u32 {
        let entry = self.info_word(n);
        self.run(entry, args, false, 0x2000).0.d[0]
    }

    fn route_set(&mut self, route: u32) {
        self.call(7, &[route]);
    }

    fn new_down(&mut self, code: u32) -> u32 {
        self.call(5, &[code])
    }

    fn claim(&mut self, code: u32, cookie: u32) {
        self.call(6, &[code, cookie]);
    }

    fn unwind(&mut self, cookie: u32, call: u32) {
        self.call(8, &[cookie, call]);
    }

    /// The receiver word of firmware key `key`.
    fn entry(&mut self, key: u32) -> u32 {
        let table = self.info_word(9);
        self.ram.read32(table + 4 * key).unwrap()
    }

    /// The counter `n` of the capture (the order of `Counters`: masked, range, orphan, routed, claimed_subscriber, claimed_view, stale).
    fn counter(&mut self, n: u32) -> u32 {
        let table = self.info_word(11);
        self.ram.read32(table + 4 * n).unwrap()
    }

    /// The route's calls and the arguments of the last one (cookie, code, flags).
    fn routed(&mut self) -> (u32, [u32; 3]) {
        let mut word = |at: u32| self.ram.read32(ROUTED + at).unwrap();
        (word(0), [word(4), word(8), word(12)])
    }

    /// The key walker's hook with the event `(vc, ev)`.
    fn key(&mut self, vc: u32, ev: u32) -> (Cpu, End) {
        self.key_in(vc, ev, 0x2000)
    }

    /// The hook with the event `(vc, ev)` in the status register `sr`.
    fn key_in(&mut self, vc: u32, ev: u32, sr: u16) -> (Cpu, End) {
        let hook = self.sym("input_key_walk_hook");
        self.run(hook, &[vc, ev], true, sr)
    }
}

/// The value of `const NAME: u32 = value;` in the info table's source: decimal or `0x` hexadecimal, `_` between digits.
fn info_const(name: &str) -> u32 {
    let text =
        std::fs::read_to_string(root().join("runtime/platform/input/src/rs/src/keys_info.rs"))
            .unwrap();
    let prefix = format!("const {name}: u32 = ");
    let word = text
        .lines()
        .find_map(|l| l.strip_prefix(&prefix)?.split(';').next())
        .unwrap_or_else(|| panic!("{name} is not defined in keys_info.rs"))
        .replace('_', "");
    match word.strip_prefix("0x") {
        Some(h) => u32::from_str_radix(h, 16).unwrap(),
        None => word.parse().unwrap(),
    }
}

fn rigs() -> Option<Vec<(String, Rig)>> {
    let lib = common::library::committed_repo();
    let rigs: Vec<(String, Rig)> = devdata::all()
        .iter()
        .filter_map(|d| Rig::new(&lib, &d.short).map(|r| (d.short.clone(), r)))
        .collect();
    assert!(!rigs.is_empty(), "a device has the key walker");
    Some(rigs)
}

#[test]
fn the_built_object_publishes_the_magic_and_version_of_the_header() {
    let Some(rigs) = rigs() else {
        return;
    };
    for (dev, mut rig) in rigs {
        let info = rig.sym("input_keys_info");
        assert_eq!(
            rig.ram.read32(info).unwrap(),
            info_const("MAGIC"),
            "{dev}: magic"
        );
        assert_eq!(
            rig.ram.read32(info + 4).unwrap(),
            info_const("VERSION"),
            "{dev}: version"
        );
    }
}

#[test]
fn the_hook_passes_an_event_with_no_subscriber_to_the_tail_untouched() {
    let Some(rigs) = rigs() else {
        return;
    };
    for (dev, mut rig) in rigs {
        let (cpu, end) = rig.key(VC, EV);
        assert_eq!(end, End::Tail, "{dev}");
        assert_eq!(cpu.d[0], 0xd0d0_0000, "{dev}: d0 is live at the tail");
    }
}

#[test]
fn a_subscriber_gets_the_event_and_the_one_that_consumes_it_ends_the_walk() {
    let Some(rigs) = rigs() else {
        return;
    };
    for (dev, mut rig) in rigs {
        assert_eq!(rig.subscribe(PASSER), 0, "{dev}: slot 0");
        assert_eq!(rig.subscribe(CONSUMER), 1, "{dev}: slot 1");
        assert_eq!(rig.subscribe(CONSUMER), -2, "{dev}: subscribed already");
        // the consumer sees the walker's arguments and answers 1: the hook returns to the caller with d0 = 1
        let (cpu, end) = rig.key(VC, EV);
        assert_eq!((end, cpu.d[0]), (End::Returned, 1), "{dev}");
        // other arguments: it answers 0 and the event reaches the tail
        let (cpu, end) = rig.key(VC, EV_OTHER);
        assert_eq!(end, End::Tail, "{dev}");
        assert_eq!(cpu.d[0], 0xd0d0_0000, "{dev}: d0 is live at the tail");
        // the release of the claimed key is consumed, whatever the subscriber answers (it answers 0 for this event)
        assert_eq!(
            rig.key(VC, EV_UP).1,
            End::Returned,
            "{dev}: the claimed key's release"
        );
        // unsubscribed, it is not called any more: the same press is the firmware's
        assert_eq!(rig.unsubscribe(CONSUMER), 0, "{dev}");
        assert_eq!(rig.unsubscribe(CONSUMER), -3, "{dev}: not subscribed");
        assert_eq!(rig.key(VC, EV).1, End::Tail, "{dev}");
    }
}

#[test]
fn a_nonzero_interrupt_mask_passes_to_the_tail_and_calls_no_subscriber() {
    let Some(rigs) = rigs() else {
        return;
    };
    for (dev, mut rig) in rigs {
        assert_eq!(rig.subscribe(CONSUMER), 0, "{dev}");
        // in task context the consumer takes the event
        assert_eq!(rig.key_in(VC, EV, 0x2000).1, End::Returned, "{dev}");
        // under any interrupt mask the same event reaches the tail, intact, and is counted (the `masked` counter, the first word of the capture state)
        let counter = rig.sym("key_capture_state");
        assert_eq!(
            rig.ram.read32(counter).unwrap(),
            0,
            "{dev}: nothing skipped yet"
        );
        for (i, sr) in [0x2100, 0x2400, 0x2700].into_iter().enumerate() {
            let (cpu, end) = rig.key_in(VC, EV_OTHER, sr);
            assert_eq!(
                rig.ram.read32(counter).unwrap(),
                i as u32 + 1,
                "{dev}: counted"
            );
            assert_eq!(end, End::Tail, "{dev}: sr {sr:#x}");
            assert_eq!(cpu.d[0], 0xd0d0_0000, "{dev}: d0 is live at the tail");
        }
    }
}

const FIRMWARE_RECEIVER: u32 = 1 << 24;
const ORPHAN_RECEIVER: u32 = 4 << 24;
const VIEW_RECEIVER: u32 = 3 << 24;
const ROUTED_COUNTER: u32 = 3;
const CLAIMED_VIEW_COUNTER: u32 = 5;

#[test]
fn a_view_claims_the_new_down_and_the_route_gets_its_up_with_the_cookie() {
    let Some(rigs) = rigs() else {
        return;
    };
    for (dev, mut rig) in rigs {
        rig.route_set(ROUTE);
        // the press of key 5 passes to the stock walker; its view asks and claims
        assert_eq!(rig.key(VC, EV).1, End::Tail, "{dev}");
        assert_eq!(rig.entry(5), FIRMWARE_RECEIVER, "{dev}: the stock walker's");
        assert_eq!(rig.new_down(5), 1, "{dev}: a new down nobody took");
        assert_eq!(rig.new_down(6), 0, "{dev}: another key");
        rig.claim(6, COOKIE);
        assert_eq!(
            rig.entry(5),
            FIRMWARE_RECEIVER,
            "{dev}: a claim of another key changes nothing"
        );
        rig.claim(5, COOKIE);
        assert_eq!(rig.entry(5), VIEW_RECEIVER | COOKIE, "{dev}: the view's");
        assert_eq!(rig.counter(CLAIMED_VIEW_COUNTER), 1, "{dev}");
        assert_eq!(rig.new_down(5), 0, "{dev}: taken now");
        // its up is consumed and delivered: the cookie, the code, the flags
        assert_eq!(rig.key(VC, EV_UP).1, End::Returned, "{dev}");
        assert_eq!(rig.routed(), (1, [COOKIE, 5, 0x10]), "{dev}");
        assert_eq!(rig.counter(ROUTED_COUNTER), 1, "{dev}");
        assert_eq!(rig.entry(5), 0, "{dev}: the key is up");
    }
}

#[test]
fn an_unwind_orphans_the_keys_of_the_view_and_calls_the_route_only_when_asked() {
    let Some(rigs) = rigs() else {
        return;
    };
    for (dev, mut rig) in rigs {
        rig.route_set(ROUTE);
        for (call, routed) in [(1, 1), (0, 1)] {
            assert_eq!(rig.key(VC, EV).1, End::Tail, "{dev}");
            rig.claim(5, COOKIE);
            rig.unwind(COOKIE, call);
            assert_eq!(rig.entry(5), ORPHAN_RECEIVER, "{dev}: call {call}");
            assert_eq!(rig.routed().0, routed, "{dev}: call {call}");
            // the up of an orphaned key is consumed with no delivery
            assert_eq!(rig.key(VC, EV_UP).1, End::Returned, "{dev}");
            assert_eq!(rig.routed().0, routed, "{dev}: no delivery");
        }
        // the one delivery was the synthetic up of the first unwind
        assert_eq!(rig.routed().1, [COOKIE, 5, 0x8000_0000], "{dev}");
    }
}
