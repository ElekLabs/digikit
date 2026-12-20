//! The key-release queue of `key_defer.c` (`key_defer.h`).

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::marker::{PhantomData, PhantomPinned};

/// An action of the queue: `run(ctx, arg)` when the key of the press is released.
pub type DeferFn = unsafe extern "C" fn(*mut c_void, u32);

/// The C queue `ui_defer`, which the pool only reaches through pointers: the queue is owned by C (`defer_queue.c` on the device, the test on the host) and may be used by others at the same time.
#[repr(C)]
pub struct KeyDefer {
    _state: UnsafeCell<[u8; 0]>,
    _marker: PhantomData<(*mut u8, PhantomPinned)>,
}

extern "C" {
    fn ui_defer_enter(d: *mut KeyDefer, code: u32);
    fn ui_defer_leave(d: *mut KeyDefer);
    fn ui_defer_active(d: *const KeyDefer) -> i32;
    fn ui_defer_add(
        d: *mut KeyDefer,
        owner: usize,
        run: DeferFn,
        ctx: *mut c_void,
        arg: u32,
    ) -> i32;
    fn ui_defer_released(d: *mut KeyDefer, code: u32) -> i32;
    fn ui_defer_cancel(d: *mut KeyDefer, run: DeferFn, ctx: *mut c_void, arg: u32) -> i32;
    fn ui_defer_pending(d: *const KeyDefer) -> u32;
}

impl KeyDefer {
    fn raw(&self) -> *mut KeyDefer {
        core::ptr::from_ref(self).cast_mut()
    }

    /// Around a module key callback on a press of `code`.
    pub(crate) fn enter(&self, code: u32) {
        // SAFETY: `self` is a live `ui_defer` (the pool is given one by its owner).
        unsafe { ui_defer_enter(self.raw(), code) };
    }

    pub(crate) fn leave(&self) {
        // SAFETY: as `enter`.
        unsafe { ui_defer_leave(self.raw()) };
    }

    /// Whether a press callback runs (an action must wait for the release).
    pub(crate) fn active(&self) -> bool {
        // SAFETY: as `enter`.
        unsafe { ui_defer_active(self.raw()) != 0 }
    }

    /// Queues `run(ctx, arg)` for the release of the running press: 0, or a negative code when the queue is full or the poll cannot start.
    #[allow(
        clippy::not_unsafe_ptr_arg_deref,
        reason = "`ctx` is an opaque pointer that is only handed back to the module or to C, never dereferenced here"
    )]
    pub(crate) fn add(&self, owner: usize, run: DeferFn, ctx: *mut c_void, arg: u32) -> i32 {
        // SAFETY: as `enter`; `run` is called later with `ctx` and `arg` as given, which the caller keeps valid until it runs or is cancelled.
        unsafe { ui_defer_add(self.raw(), owner, run, ctx, arg) }
    }

    /// A release of `code` reached the view: whether an action waits for it.
    pub(crate) fn released(&self, code: u32) -> bool {
        // SAFETY: as `enter`.
        unsafe { ui_defer_released(self.raw(), code) != 0 }
    }

    /// Removes the queued action `(run, ctx, arg)`; whether it was there.
    #[allow(
        clippy::not_unsafe_ptr_arg_deref,
        reason = "`ctx` is an opaque pointer that is only handed back to the module or to C, never dereferenced here"
    )]
    pub(crate) fn cancel(&self, run: DeferFn, ctx: *mut c_void, arg: u32) -> bool {
        // SAFETY: as `enter`.
        unsafe { ui_defer_cancel(self.raw(), run, ctx, arg) != 0 }
    }

    /// How many actions wait.
    pub(crate) fn pending(&self) -> u32 {
        // SAFETY: as `enter`.
        unsafe { ui_defer_pending(self.raw()) }
    }
}
