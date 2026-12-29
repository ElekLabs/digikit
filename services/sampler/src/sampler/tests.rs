use std::cell::{Cell, RefCell};

use dkrt_abi::provider::{Command, Provider, Ticker};
use dkrt_test_support::FakeCore;

use super::*;
use crate::capture::{Next, LEASE_SECONDS};
use crate::fake::FakeRegs;
use crate::pit::{self, Regs};

const TABLE: u32 = 0x4000_0000;
const HANDLER: u32 = 0x4700_0100;

/// A chip over [`FakeRegs`] that owns the blocks it gave out.
#[derive(Default)]
struct FakeChip {
    regs: FakeRegs,
    blocks: RefCell<Vec<*mut u8>>,
    published: Cell<*const Capture>,
    full: Cell<bool>,
    no_handler: Cell<bool>,
}

fn layout() -> std::alloc::Layout {
    std::alloc::Layout::new::<Capture>()
}

impl Regs for FakeChip {
    fn read8(&self, at: u32) -> u8 {
        self.regs.read8(at)
    }
    fn read16(&self, at: u32) -> u16 {
        self.regs.read16(at)
    }
    fn read32(&self, at: u32) -> u32 {
        self.regs.read32(at)
    }
    fn write8(&self, at: u32, value: u8) {
        self.regs.write8(at, value)
    }
    fn write16(&self, at: u32, value: u16) {
        self.regs.write16(at, value)
    }
    fn write32(&self, at: u32, value: u32) {
        self.regs.write32(at, value)
    }
}

impl Chip for FakeChip {
    fn vector_table(&self) -> u32 {
        TABLE
    }
    fn handler(&self) -> Option<u32> {
        (!self.no_handler.get()).then_some(HANDLER)
    }
    fn alloc(&self, bytes: u32) -> *mut u8 {
        assert_eq!(bytes as usize, layout().size());
        if self.full.get() {
            return core::ptr::null_mut();
        }
        // SAFETY: the layout has a size
        let block = unsafe { std::alloc::alloc(layout()) };
        self.blocks.borrow_mut().push(block);
        block
    }
    unsafe fn free(&self, block: *mut u8) {
        let at = self.blocks.borrow().iter().position(|b| *b == block);
        self.blocks
            .borrow_mut()
            .remove(at.expect("freed twice or never taken"));
        // SAFETY: `alloc` gave it with this layout
        unsafe { std::alloc::dealloc(block, layout()) }
    }
    fn publish(&self, capture: *const Capture) {
        self.published.set(capture);
    }
}

fn sampler() -> Sampler<FakeChip> {
    Sampler::new(FakeChip::default())
}

impl Sampler<FakeChip> {
    /// The handler's work for `n` samples at `pc`.
    fn samples(&self, n: u32, pc: u32) {
        // SAFETY: published blocks are live
        let capture = unsafe { self.chip.published.get().as_ref() }.expect("a run");
        for _ in 0..n {
            if capture.take(pc, 0x2000, |_| 0x4e71) == Next::Stop {
                Pit1::stop(&self.chip);
            }
        }
    }

    fn page(&mut self, after: u32, first: u16) -> (Status, u32, u16, Vec<(u32, u32)>) {
        let mut out = [0; 860];
        let len = self.read(after, first, &mut out).unwrap();
        let be = |at: usize| u32::from_be_bytes(out[at..at + 4].try_into().unwrap());
        let rows = out[wire::PAGE_HEADER..len]
            .as_chunks::<{ wire::ROW }>()
            .0
            .iter()
            .map(|r| {
                let word = |at: usize| u32::from_be_bytes(r[at..at + 4].try_into().unwrap());
                (word(0), word(4))
            })
            .collect();
        let status = [Status::Off, Status::Running, Status::Lapsed, Status::Lost];
        let total = u16::from_be_bytes([out[28], out[29]]);
        (status[usize::from(out[1])], be(4), total, rows)
    }
}

#[test]
fn a_service_that_never_started_a_run_reads_and_writes_no_register() {
    let core = FakeCore::new();
    let mut s = sampler();
    s.stop(&core);
    s.tick(&core);
    s.page(0, 0);
    assert_eq!(s.chip.regs.writes(), []);
    assert!(s.chip.blocks.borrow().is_empty());
}

#[test]
fn stop_gives_back_the_memory_and_is_safe_to_repeat() {
    let core = FakeCore::new();
    let mut s = sampler();
    s.start(&core, 1000).unwrap();
    assert_eq!(s.status(), Status::Running);
    s.stop(&core);
    assert!(s.chip.blocks.borrow().is_empty());
    assert!(s.chip.published.get().is_null());
    s.chip.regs.forget();
    s.stop(&core);
    assert_eq!(s.chip.regs.writes(), []);
    assert_eq!(s.status(), Status::Off);
}

#[test]
fn a_second_start_changes_the_rate_of_the_run_without_touching_the_chip() {
    let core = FakeCore::new();
    let mut s = sampler();
    s.start(&core, 1000).unwrap();
    s.chip.regs.forget();
    s.start(&core, 4000).unwrap();
    assert_eq!(s.chip.regs.writes(), []);
    assert_eq!(s.chip.blocks.borrow().len(), 1);
}

#[test]
fn a_refused_start_leaves_nothing() {
    let core = FakeCore::new();
    let mut s = sampler();
    assert_eq!(s.start(&core, 99), Err(E_RANGE));
    s.chip.no_handler.set(true);
    assert_eq!(s.start(&core, 1000), Err(E_NOT_FOUND));
    s.chip.no_handler.set(false);
    s.chip.full.set(true);
    assert_eq!(s.start(&core, 1000), Err(E_NOMEM));
    assert_eq!(s.chip.regs.writes(), []);
    s.chip.full.set(false);
    s.chip.regs.set(pit::PCSR, 1);
    assert_eq!(s.start(&core, 1000), Err(E_BUSY));
    assert!(s.chip.blocks.borrow().is_empty());
    assert!(s.chip.published.get().is_null());
    assert_eq!(s.status(), Status::Off);
}

#[test]
fn the_pages_of_a_window_belong_together_and_a_repeated_request_answers_the_same() {
    let core = FakeCore::new();
    let mut s = sampler();
    s.start(&core, 1000).unwrap();
    for n in 0..110 {
        s.samples(1, 0x4000_0000 + n * 2);
    }
    let (_, window, total, first) = s.page(0, 0);
    assert_eq!((window, total, first.len()), (1, 110, 103));
    s.samples(5, 0x4100_0000);
    assert_eq!(s.page(0, 0).3, first, "the reply was lost");
    let (_, window, _, rest) = s.page(0, 103);
    assert_eq!((window, rest.len()), (1, 7));
    let (_, window, total, rows) = s.page(1, 0);
    assert_eq!((window, total, rows), (2, 1, vec![(0x4100_0000, 5)]));
}

#[test]
fn a_run_that_nobody_reads_is_ended_at_the_next_pass() {
    let core = FakeCore::new();
    let mut s = sampler();
    s.start(&core, 100).unwrap();
    s.samples(100 * LEASE_SECONDS, 0x4000_1000);
    s.tick(&core);
    assert_eq!(s.status(), Status::Lapsed);
    assert!(s.chip.blocks.borrow().is_empty());
    assert_eq!(s.chip.regs.get(pit::ICR), 0);
}

#[test]
fn a_timer_that_the_firmware_took_ends_the_run_and_is_left_to_it() {
    let core = FakeCore::new();
    let mut s = sampler();
    s.start(&core, 1000).unwrap();
    s.chip.regs.set(pit::PCSR, 0x33);
    s.tick(&core);
    assert_eq!(s.status(), Status::Lost);
    assert_eq!(s.chip.regs.get(pit::PCSR), 0x33);
}

#[test]
fn the_contract_parts_serve_the_commands_and_a_take_down_stops_the_run() {
    let core = FakeCore::new();
    let mut slot = core::mem::MaybeUninit::<Sampler<FakeChip>>::uninit();
    Sampler::<FakeChip>::start_in(&core, &mut slot).unwrap();
    // SAFETY: `start_in` wrote it
    let mut s = unsafe { slot.assume_init() };
    let mut out = [0; 860];
    let len = s
        .command(&core, wire::OP_START, &1000u16.to_be_bytes(), &mut out)
        .unwrap();
    assert_eq!((len, out[1]), (wire::STATE_LEN, 1));
    assert_eq!(
        s.command(&core, wire::OP_READ, &[0], &mut out),
        Err(E_CONTRACT)
    );
    Ticker::tick(&mut s, &core, 0);
    Provider::stop(&mut s, &core);
    assert_eq!(s.status(), Status::Off);
    assert!(s.chip.blocks.borrow().is_empty());
}
