//! One lock for the tests that drive the runtime statics (card, arena, registry, transport buffers).
//!
//! `lock` only takes the lock. `lock_with_package` also gives the core the package's table, as `init_once` does on the device (the host tests do not run
//! `init_once`: it maps the arena at a device address); a test of a core with no package takes the plain lock, or runs inside `hooks::without_package`.
use dkrt_abi::dev_addr::SpaceGuard;
use dkrt_test_support::address_map::AddressMap;
use std::rc::Rc;
use std::sync::{LockResult, Mutex, MutexGuard};

/// The device addresses of a test thread: a map that holds the statics the runtime converts (`DevAddr::of_static`), installed for the life of the thread (each test runs on its own
/// thread). A test that maps memory of its own (`TestArena`, `FakePlatform`) installs its map on top.
struct ThreadSpace {
    // the guard shares the map and drops first
    _space: SpaceGuard<'static>,
    _map: Rc<AddressMap>,
}

std::thread_local! {
    static SPACE: ThreadSpace = {
        let map = Rc::new(AddressMap::new());
        ThreadSpace { _space: map.install_shared(), _map: map }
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

/// No module record enrolled: the resident's index (`DKRT_INDEX`), which is the package's index too; no sink set: a sink is the device address of a function in the map of the
/// thread that set it, so a sink a finished test left behind would name nothing (or another function) in the map of the next test. No module is draining.
fn reset_index() {
    unsafe {
        crate::dlog::test_reset_sinks();
        crate::package::module_cmds::test_reset_draining();
        *core::ptr::addr_of_mut!(crate::state::DKRT_INDEX) =
            [core::ptr::null_mut(); dkrt_abi::REC_CEIL];
    }
}

/// The word a module passes for the function `f`: its device address in the map of this thread (`DevAddr::of_code`), as the tests of the adapter entries (`dkrt_poll_add`,
/// `dkrt_job_post`, `dk_debug_log_sink_set`) hand a host function over. The same function has the same word for the life of the thread.
pub(crate) fn code_word(f: *const ()) -> usize {
    dkrt_abi::dev_addr::DevAddr::of_code(f).get() as usize
}

std::thread_local! {
    /// The guard of `lock_shared_with_package` while a holder on this thread lives.
    static SHARED: std::cell::RefCell<std::rc::Weak<MutexGuard<'static, ()>>> = const { std::cell::RefCell::new(std::rc::Weak::new()) };
}

/// The lock with the package installed (`lock_with_package`), shared by every holder on this thread: a test that builds several fixtures that each need the lock holds it once, and the
/// last holder to drop releases it.
pub(crate) fn lock_shared_with_package() -> std::rc::Rc<MutexGuard<'static, ()>> {
    SHARED.with(|w| {
        if let Some(g) = w.borrow().upgrade() {
            return g;
        }
        let g = std::rc::Rc::new(LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner()));
        *w.borrow_mut() = std::rc::Rc::downgrade(&g);
        g
    })
}

pub(crate) static LOCK: TestLock = TestLock(Mutex::new(()));
