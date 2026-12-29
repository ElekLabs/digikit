//! `UiTask<T>`: the owner of a value that only the UI task touches (a `static` that is not `static mut`).

/// A value of the image that is read and written in the UI task only (the key walk, the seams core/ui calls from its tick, `key_subscribe` and `key_unsubscribe` of a service's start and stop,
/// the directory of the system package). The UI task is the firmware's main-OS task: the boot hook runs in it too.
/// One task, no interrupt: the `Cell`s inside need no lock, which is what makes the value fit in a `static`.
#[repr(transparent)]
pub struct UiTask<T>(T);

// SAFETY: the contract above: one task reads and writes the value, so no two threads ever reach it. Host tests hold a value of their own per test.
unsafe impl<T> Sync for UiTask<T> {}

impl<T> UiTask<T> {
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    pub const fn get(&self) -> &T {
        &self.0
    }
}
