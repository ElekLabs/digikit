//! `AddressMap`: the host's map between device addresses and host memory and code, the `AddressSpace` that `FakeCore` and `FakePlatform` install for `DevAddr`: the one implementation.
//!
//! `map(range, host_ptr)` says that the device addresses of `range` are the bytes at `host_ptr`; `intern_fn` gives a host function a device address in a code range that no memory
//! mapping covers. An address that nothing covers is an error of the test, not of the code under test: every lookup answers `None` and `DevAddr` panics with the address.

use core::cell::{Cell, RefCell};
use core::ops::Range;
use dkrt_abi::dev_addr::{install, install_shared, with_space, AddressSpace, SpaceGuard};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::vec::Vec;

/// The first device address that `intern_fn` hands out; one function takes `FN_STEP` addresses.
const FN_BASE: u32 = 0xF000_0000;
const FN_STEP: u32 = 4;
/// The first device address that `place` hands out; the arena is below, the function range above.
const PLACE_BASE: u32 = 0x4000_0000;
/// The first device address of a static (`of_host_static`); the placed objects are below, the function range above.
const STATIC_BASE: u32 = 0x6000_0000;

struct Mapping {
    range: Range<u32>,
    host: *mut u8,
}

impl Mapping {
    fn len(&self) -> usize {
        (self.range.end - self.range.start) as usize
    }
}

/// The mappings, ordered twice so that each lookup is a search: by device start (`to_host`, the overlap check of a device range) and by host start (`of_host`, `place`). Neither
/// order allows overlap, so the one candidate of a lookup is the mapping with the greatest start at or below the key.
#[derive(Default)]
struct Mappings {
    by_device: BTreeMap<u32, Mapping>,
    /// Host start to device start.
    by_host: BTreeMap<usize, u32>,
}

impl Mappings {
    /// The mapping whose host bytes contain `p`.
    fn containing_host(&self, p: usize) -> Option<&Mapping> {
        let (&start, &device) = self.by_host.range(..=p).next_back()?;
        let m = &self.by_device[&device];
        (p < start + m.len()).then_some(m)
    }
}

#[derive(Default)]
pub struct AddressMap {
    maps: RefCell<Mappings>,
    fns: RefCell<Vec<usize>>,
    /// Device addresses of code that is no code of this process (a test's image holds the addresses of a 32-bit machine): `to_host_fn` gives such an address as the function
    /// pointer, which the test may compare but never calls.
    fake_code: RefCell<Vec<Range<u32>>>,
    /// The bytes `place` has handed out so far.
    placed: Cell<u32>,
    /// The bytes of statics handed out so far (`of_host_static`), from `STATIC_BASE` on. The statics are this map's, numbered in the order this map met them, so the address of a
    /// static depends on what its own test did before and on nothing else, and a static registered from a heap or stack pointer goes with the map.
    statics: Cell<u32>,
}

impl AddressMap {
    pub fn new() -> AddressMap {
        AddressMap::default()
    }

    /// The device addresses of `range` are the bytes from `host`, which stay valid while the map is installed. A range that overlaps a mapped one, on the device side or the host
    /// side, panics: one device address would name two objects, or one object two addresses.
    pub fn map(&self, range: Range<u32>, host: *mut u8) {
        assert!(range.start < range.end, "an empty device range");
        assert!(
            range.end <= FN_BASE,
            "device range {:#x}..{:#x} overlaps the function range from {FN_BASE:#x}",
            range.start,
            range.end
        );
        let mut maps = self.maps.borrow_mut();
        let below = maps.by_device.range(..range.end).next_back();
        assert!(
            below.is_none_or(|(_, m)| m.range.end <= range.start),
            "device range {:#x}..{:#x} overlaps a mapped one",
            range.start,
            range.end
        );
        let (start, end) = (
            host as usize,
            host as usize + (range.end - range.start) as usize,
        );
        let below = maps.by_host.range(..end).next_back();
        assert!(
            below.is_none_or(|(&h, &d)| h + maps.by_device[&d].len() <= start),
            "the host memory at {start:#x} ({} bytes) is mapped already, at another device address",
            end - start
        );
        maps.by_host.insert(start, range.start);
        maps.by_device.insert(range.start, Mapping { range, host });
    }

    /// The device address of the host memory of `len` bytes at `host`: the one it has, or a new range from `PLACE_BASE` on. The memory stays valid while the map is installed.
    /// Placing memory again asks for the same bytes or fewer: a larger size than the first placing is an error of the test (the tail would have no address), so it panics.
    pub fn place(&self, host: *mut u8, len: usize) -> u32 {
        let len = len.max(4);
        if let Some(m) = self.maps.borrow().containing_host(host as usize) {
            let end = m.host as usize + m.len();
            assert!(
                host as usize + len <= end,
                "the host memory at {:#x} is placed with {} bytes, and is asked for again with {len}: {} bytes past it have no device address",
                m.host as usize,
                m.len(),
                host as usize + len - end
            );
            return m.range.start + (host as usize - m.host as usize) as u32;
        }
        let start = PLACE_BASE + self.placed.get();
        let step = ((len as u32 + 15) & !15).max(16);
        assert!(
            start + step <= STATIC_BASE,
            "the placed memory fills the arena range ({PLACE_BASE:#x}..{STATIC_BASE:#x})"
        );
        self.placed.set(self.placed.get() + step);
        self.map(start..start + len as u32, host);
        start
    }

    /// The memory placed at `host` goes: its device addresses are free again (the memory is freed). Nothing happens when none is placed there.
    pub fn release(&self, host: *mut u8) {
        let mut maps = self.maps.borrow_mut();
        if let Some(device) = maps.by_host.remove(&(host as usize)) {
            maps.by_device.remove(&device);
        }
    }

    /// The device range that covers the host memory at `host`, as `place` or `map` gave it, or `None` when nothing maps it.
    pub fn range_of(&self, host: *const u8) -> Option<Range<u32>> {
        let maps = self.maps.borrow();
        maps.containing_host(host as usize).map(|m| m.range.clone())
    }

    /// The device addresses of `range` are code of a machine that is not this process: a conversion of one of them to a function gives a pointer with that address as its value, which
    /// must not be called. The test that has such an image says so here, so that every other unknown address stays an error.
    pub fn fake_code(&self, range: Range<u32>) {
        assert!(range.start < range.end, "an empty device range");
        self.fake_code.borrow_mut().push(range);
    }

    fn is_fake_code(&self, a: u32) -> bool {
        self.fake_code.borrow().iter().any(|r| r.contains(&a))
    }

    /// The device address of the host function at `f`: the same address for the same function.
    pub fn intern_fn(&self, f: usize) -> u32 {
        let mut fns = self.fns.borrow_mut();
        let i = match fns.iter().position(|&g| g == f) {
            Some(i) => i,
            None => {
                fns.push(f);
                fns.len() - 1
            }
        };
        FN_BASE + i as u32 * FN_STEP
    }

    /// Make this map the address space of `DevAddr` on this thread until the guard drops.
    pub fn install(&self) -> SpaceGuard<'_> {
        install(self)
    }

    /// Make this map the address space of `DevAddr` on this thread until the guard drops; the guard keeps the map alive, so it has no borrow to outlive. The guard is `!Send`: it
    /// drops on the thread that installed it.
    pub fn install_shared(self: &Rc<Self>) -> SpaceGuard<'static> {
        install_shared(self.clone())
    }

    /// Run `body` with this map as the address space of `DevAddr` on this thread; the previous space returns afterwards, also on unwind.
    pub fn with_addresses<R>(&self, body: impl FnOnce() -> R) -> R {
        with_space(self, body)
    }
}

impl AddressSpace for AddressMap {
    fn of_host(&self, p: *const u8) -> Option<u32> {
        let p = p as usize;
        let maps = self.maps.borrow();
        let m = maps.containing_host(p)?;
        Some(m.range.start + (p - m.host as usize) as u32)
    }

    fn of_host_static(&self, p: *const u8, len: usize) -> u32 {
        // what this map placed or mapped, statics it met before included, has its address
        if let Some(a) = self.of_host(p) {
            return a;
        }
        let len = len.max(1) as u32;
        let start = STATIC_BASE + self.statics.get();
        let step = (len + 15) & !15;
        assert!(
            start + step <= FN_BASE,
            "the statics fill their range ({STATIC_BASE:#x}..{FN_BASE:#x})"
        );
        self.statics.set(self.statics.get() + step);
        self.map(start..start + len, p as *mut u8);
        start
    }

    fn of_host_fn(&self, f: usize) -> u32 {
        // the function pointer of a fake code address is that address (`to_host_fn`)
        if let Some(a) = u32::try_from(f).ok().filter(|a| self.is_fake_code(*a)) {
            return a;
        }
        self.intern_fn(f)
    }

    fn to_host(&self, a: u32) -> Option<*mut u8> {
        let maps = self.maps.borrow();
        let (_, m) = maps.by_device.range(..=a).next_back()?;
        m.range
            .contains(&a)
            .then(|| m.host.wrapping_add((a - m.range.start) as usize))
    }

    fn to_host_fn(&self, a: u32) -> Option<usize> {
        if self.is_fake_code(a) {
            return Some(a as usize);
        }
        let i = a.checked_sub(FN_BASE)?;
        if i % FN_STEP != 0 {
            return None;
        }
        self.fns.borrow().get((i / FN_STEP) as usize).copied()
    }
}

#[cfg(test)]
mod tests;
