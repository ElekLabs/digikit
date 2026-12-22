//! One lock for the tests that drive the runtime statics (card, arena, registry, transport buffers).
//!
//! `lock` only takes the lock. `lock_with_package` also gives the core the package's table, as `init_once` does on the device (the host tests do not run
//! `init_once`: it maps the arena at a device address); a test of a core with no package takes the plain lock, or runs inside `hooks::without_package`.
use dkrt_abi::dev_addr::SpaceGuard;
use dkrt_test_support::address_map::AddressMap;
use std::boxed::Box;
use std::sync::{LockResult, Mutex, MutexGuard};

/// The device addresses of a test thread: a map that holds the statics the runtime converts (`DevAddr::of_static`), installed for the life of the thread (each test runs on its own
/// thread). A test that maps memory of its own (`TestArena`, `FakePlatform`) installs its map on top.
struct ThreadSpace {
    // the guard borrows the box: it drops first
    _space: SpaceGuard<'static>,
    _map: Box<AddressMap>,
}

std::thread_local! {
    static SPACE: ThreadSpace = {
        let map = Box::new(AddressMap::new());
        // SAFETY: the box is owned by the value next to the guard and never moves; the guard is the first field, so it drops before the box.
        let space = unsafe { core::mem::transmute::<SpaceGuard<'_>, SpaceGuard<'static>>(map.install()) };
        ThreadSpace { _space: space, _map: map }
    };
}

pub(crate) struct TestLock(Mutex<()>);

impl TestLock {
    pub(crate) fn lock(&'static self) -> LockResult<MutexGuard<'static, ()>> {
        SPACE.with(|_| ());
        let guard = self.0.lock();
        // a finished test may have left a record of its own host block in the index
        reset_index();
        guard
    }

    /// The lock, with the package installed for the scope of the guard's test.
    pub(crate) fn lock_with_package(&'static self) -> LockResult<MutexGuard<'static, ()>> {
        SPACE.with(|_| ());
        let guard = self.0.lock();
        reset_index();
        // SAFETY: the lock is held, so no other test reads or swaps the installed table.
        let _ = crate::platform::TEST_INFO
            .set(|h| unsafe { crate::package::cleanup_tests::test_info(h) });
        unsafe {
            crate::package::resident::install(&crate::resident::TABLE)
                .expect("the resident table fits the package");
            crate::hooks::install(
                &crate::package::hooks::HOOKS,
                dkrt_abi::resident::RESIDENT_MINOR,
            );
        }
        guard
    }
}

/// No module record enrolled: the resident's index (`DKRT_INDEX`), which is the package's index too.
fn reset_index() {
    unsafe {
        *core::ptr::addr_of_mut!(crate::state::DKRT_INDEX) =
            [core::ptr::null_mut(); dkrt_abi::REC_CEIL];
    }
}

pub(crate) static LOCK: TestLock = TestLock(Mutex::new(()));
