//! `AddressMap`: the host's map between device addresses and host memory and code, the `AddressSpace` that `FakeCore` and `FakePlatform` install for `DevAddr`: the one implementation.
//!
//! `map(range, host_ptr)` says that the device addresses of `range` are the bytes at `host_ptr`; `intern_fn` gives a host function a device address in a code range that no memory
//! mapping covers. An address that nothing covers is an error of the test, not of the code under test: every lookup answers `None` and `DevAddr` panics with the address.

use core::cell::{Cell, RefCell};
use core::ops::Range;
use dkrt_abi::dev_addr::{install, with_space, AddressSpace, SpaceGuard};
use std::sync::Mutex;
use std::vec::Vec;

/// The first device address that `intern_fn` hands out; one function takes `FN_STEP` addresses.
const FN_BASE: u32 = 0xF000_0000;
const FN_STEP: u32 = 4;
/// The first device address that `place` hands out; the arena is below, the function range above.
const PLACE_BASE: u32 = 0x4000_0000;
/// The first device address of a static (`of_host_static`); the placed objects are below, the function range above.
const STATIC_BASE: u32 = 0x6000_0000;

/// The device addresses of the statics of the test binary. A static lives as long as the process and a service file keeps words that name it in its own statics (a published graph), so
/// its address is the process's, not the map's: every map that is asked for it maps the same device range. The extents are exact: a static is asked for by its whole extent or a part
/// of what was registered.
static STATICS: Mutex<Vec<(usize, usize, u32)>> = Mutex::new(Vec::new());

struct Mapping {
    range: Range<u32>,
    host: *mut u8,
}

#[derive(Default)]
pub struct AddressMap {
    maps: RefCell<Vec<Mapping>>,
    fns: RefCell<Vec<usize>>,
    /// The bytes `place` has handed out so far.
    placed: Cell<u32>,
}

impl AddressMap {
    pub fn new() -> AddressMap {
        AddressMap::default()
    }

    /// The device addresses of `range` are the bytes from `host`, which stay valid while the map is installed.
    pub fn map(&self, range: Range<u32>, host: *mut u8) {
        assert!(range.start < range.end, "an empty device range");
        assert!(
            range.end <= FN_BASE,
            "device range {:#x}..{:#x} overlaps the function range from {FN_BASE:#x}",
            range.start,
            range.end
        );
        let mut maps = self.maps.borrow_mut();
        assert!(
            maps.iter()
                .all(|m| range.end <= m.range.start || m.range.end <= range.start),
            "device range {:#x}..{:#x} overlaps a mapped one",
            range.start,
            range.end
        );
        maps.push(Mapping { range, host });
    }

    /// The device address of the host memory of `len` bytes at `host`: the one it has, or a new range from `PLACE_BASE` on. The memory stays valid while the map is installed.
    pub fn place(&self, host: *mut u8, len: usize) -> u32 {
        let len = len.max(4);
        if let Some(a) = self.of_host(host) {
            return a;
        }
        let start = PLACE_BASE + self.placed.get();
        self.placed
            .set(self.placed.get() + ((len as u32 + 15) & !15).max(16));
        self.map(start..start + len as u32, host);
        start
    }

    /// The memory placed at `host` goes: its device addresses are free again (the memory is freed). Nothing happens when none is placed there.
    pub fn release(&self, host: *mut u8) {
        self.maps.borrow_mut().retain(|m| m.host != host);
    }

    /// The device range that covers the host memory at `host`, as `place` or `map` gave it, or `None` when nothing maps it.
    pub fn range_of(&self, host: *const u8) -> Option<Range<u32>> {
        let a = self.of_host(host)?;
        self.maps
            .borrow()
            .iter()
            .find(|m| m.range.contains(&a))
            .map(|m| m.range.clone())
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

    /// Run `body` with this map as the address space of `DevAddr` on this thread; the previous space returns afterwards, also on unwind.
    pub fn with_addresses<R>(&self, body: impl FnOnce() -> R) -> R {
        with_space(self, body)
    }
}

impl AddressSpace for AddressMap {
    fn of_host(&self, p: *const u8) -> Option<u32> {
        let p = p as usize;
        for m in self.maps.borrow().iter() {
            let base = m.host as usize;
            let len = (m.range.end - m.range.start) as usize;
            if p >= base && p < base + len {
                return Some(m.range.start + (p - base) as u32);
            }
        }
        None
    }

    fn of_host_static(&self, p: *const u8, len: usize) -> u32 {
        // what this map placed or mapped is not a static of the process
        if let Some(a) = self.of_host(p) {
            return a;
        }
        let len = len.max(4);
        let at = p as usize;
        let (host, size, dev) = {
            let mut all = STATICS.lock().unwrap_or_else(|e| e.into_inner());
            match all.iter().find(|(h, n, _)| at >= *h && at < *h + *n) {
                Some(&(h, n, d)) => {
                    assert!(
                        at + len <= h + n,
                        "the static at {at:#x} ({len} bytes) reaches past the {n} bytes registered at {h:#x}"
                    );
                    (h, n, d)
                }
                None => {
                    assert!(
                        all.iter().all(|(h, n, _)| at + len <= *h || *h + *n <= at),
                        "the static at {at:#x} ({len} bytes) overlaps a registered one"
                    );
                    let next = all
                        .iter()
                        .map(|(_, n, d)| d + ((*n as u32 + 15) & !15))
                        .max()
                        .unwrap_or(STATIC_BASE);
                    all.push((at, len, next));
                    (at, len, next)
                }
            }
        };
        if self.of_host(host as *const u8).is_none() {
            self.map(dev..dev + size as u32, host as *mut u8);
        }
        dev + (at - host) as u32
    }

    fn of_host_fn(&self, f: usize) -> u32 {
        self.intern_fn(f)
    }

    fn to_host(&self, a: u32) -> Option<*mut u8> {
        let maps = self.maps.borrow();
        let m = maps.iter().find(|m| m.range.contains(&a))?;
        Some(m.host.wrapping_add((a - m.range.start) as usize))
    }

    fn to_host_fn(&self, a: u32) -> Option<usize> {
        let i = a.checked_sub(FN_BASE)?;
        if i % FN_STEP != 0 {
            return None;
        }
        self.fns.borrow().get((i / FN_STEP) as usize).copied()
    }
}

#[cfg(test)]
mod tests;
