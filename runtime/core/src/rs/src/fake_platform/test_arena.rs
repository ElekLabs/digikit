//! The module arena for host tests: the arena words of the runtime state are global, the address map of `DevAddr` is per thread, so a test that touches the arena holds
//! one `TestArena` (the test lock with this thread's map of the arena), and the arena is down again when it drops.

use crate::memory::GuardedBlock;
use crate::test_lock::LOCK;
use core::cell::Cell;
use dkrt_abi::dev_addr::SpaceGuard;
use dkrt_test_support::address_map::AddressMap;
use std::boxed::Box;
use std::rc::Rc;
use std::sync::MutexGuard;

/// The device address of the host RAM that stands for the firmware heap in a test, and its size: the arena block and 1.5 MiB for a package.
const HEAP_BASE: u32 = 0x2000_0000;
const HEAP_BYTES: usize = GuardedBlock::span(dkrt_sdk::ARENA_BYTES as u32) as usize + (3 << 19);

std::thread_local! {
    /// The maps of the arenas this thread has up, the newest last.
    static UP: core::cell::RefCell<std::vec::Vec<Rc<AddressMap>>> = const { core::cell::RefCell::new(std::vec::Vec::new()) };
}

/// The address space of this thread while it has an arena up: the newest one, which hides the spaces installed before it. A host test that maps more memory under an arena
/// maps it here.
pub(crate) fn newest_map() -> Option<Rc<AddressMap>> {
    UP.with(|up| up.borrow().last().cloned())
}

/// A map of host RAM as the firmware heap installed as the address space of this thread, with the boot's arena claim made from it (the package block is claimed by what stage 1
/// places, from the same heap). Dropping it releases the claim, uninstalls the map and clears the arena's free list in the state (0, as when the runtime has not run `init`).
pub(crate) struct ArenaMap {
    // the guard shares `map` and is dropped first (`Drop`)
    space: Option<SpaceGuard<'static>>,
    map: Rc<AddressMap>,
    // the map points into this memory, which the box keeps in place; 16-byte aligned words
    _heap: Box<[u128]>,
}

impl ArenaMap {
    /// Map the arena and install the map on this thread.
    pub(crate) fn install() -> ArenaMap {
        let map = Rc::new(AddressMap::new());
        let mut heap = std::vec![0u128; HEAP_BYTES / 16].into_boxed_slice();
        map.map(
            HEAP_BASE..HEAP_BASE + HEAP_BYTES as u32,
            heap.as_mut_ptr() as *mut u8,
        );
        let space = map.install_shared();
        // the boot's claim, from a heap that gives consecutive blocks of the RAM
        crate::memory::test_claim::claim_arena_over(crate::memory::fake_source::bump_heap(
            HEAP_BASE,
        ))
        .expect("the test heap has the arena's block");
        UP.with(|up| up.borrow_mut().push(map.clone()));
        ArenaMap {
            space: Some(space),
            map,
            _heap: heap,
        }
    }
}

impl Drop for ArenaMap {
    fn drop(&mut self) {
        unsafe {
            crate::platform::st().arena.free_head = 0;
        }
        crate::memory::test_claim::release();
        self.space.take();
        UP.with(|up| up.borrow_mut().retain(|m| !Rc::ptr_eq(m, &self.map)));
    }
}

/// The test lock and the arena map of this thread, for the scope of a test. The arena is empty and uninitialised until the test runs `arena::init`.
pub(crate) struct TestArena {
    // the map goes first, then the lock is released
    _map: ArenaMap,
    _lock: MutexGuard<'static, ()>,
}

impl TestArena {
    pub(crate) fn lock() -> TestArena {
        let lock = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        TestArena {
            _map: ArenaMap::install(),
            _lock: lock,
        }
    }
}

std::thread_local! {
    /// Whether this thread holds a `ScriptedArena`.
    static SCRIPTED: Cell<bool> = const { Cell::new(false) };
}

/// The arena (map and `init`) of a test that holds the test lock itself, for the scope of the value: a local declared after the lock guard drops before it, also on unwind, so
/// the arena words are cleared under the lock. A thread holds one at a time; a second `up` panics.
pub(crate) struct ScriptedArena {
    _map: ArenaMap,
}

impl ScriptedArena {
    pub(crate) fn up() -> ScriptedArena {
        assert!(!SCRIPTED.with(|s| s.replace(true)), "this thread's scripted arena is up already: drop the first before bringing it up again");
        let map = ArenaMap::install();
        unsafe { crate::arena::init() }
        ScriptedArena { _map: map }
    }
}

impl Drop for ScriptedArena {
    fn drop(&mut self) {
        SCRIPTED.with(|s| s.set(false));
    }
}
