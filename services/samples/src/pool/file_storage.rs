//! `FileStorage`: a storage that keeps the sample of a card file behind a handle, as the tracks use it (the calls of `dkrt_pool.h`).
//! Two exist: the stock pool (`stock_pool.rs`) and the pool over sound memory (`memory_storage/`). The tracks take it as
//! `&mut dyn FileStorage`, so that their code is in a file once, whichever storage it was built for; the one call that needs the core by its
//! type is in `StepStorage`.
use crate::pool::WindowStepFn;
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::sample_tracks::{FileId, Handle};

/// A load that has ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Done {
    pub req: u32,
    pub result: i32,
}

pub trait FileStorage {
    /// Is there a storage at all?
    fn present(&self) -> bool;

    /// # Safety
    /// `id` is readable, `path` is NUL-terminated, and `out` stays valid until the request is done.
    unsafe fn load(
        &mut self,
        req: u32,
        id: *const FileId,
        path: *const u8,
        out: *mut Handle,
    ) -> i32;

    /// # Safety
    /// `h` is readable.
    unsafe fn release(&mut self, h: *const Handle);

    /// # Safety
    /// `h` is readable.
    unsafe fn check(&mut self, h: *const Handle) -> i32;

    /// # Safety
    /// The storage is connected.
    unsafe fn free_frames(&mut self) -> u32;

    /// # Safety
    /// The storage is connected.
    unsafe fn cancel(&mut self, req: u32);

    fn peaks_present(&self) -> bool;

    /// # Safety
    /// `h` is readable and `out` writable for `capacity` bytes.
    unsafe fn peaks(&mut self, h: *const Handle, out: *mut u8, capacity: u32) -> i32;

    /// The step of a peak window, for the worker task.
    fn window_step(&self) -> Option<WindowStepFn>;
}

/// A file storage with its step of the UI pass.
pub trait StepStorage: FileStorage {
    /// One step, inside the owner: a load that ended, until there is none. A storage that reports by events has none.
    fn step<C: CoreApi>(&mut self, core: &C) -> Option<Done>;
}

/// The sound memory of an image that has none: it cannot be made.
pub enum NoMemory {}

impl FileStorage for NoMemory {
    fn present(&self) -> bool {
        match *self {}
    }
    unsafe fn load(&mut self, _: u32, _: *const FileId, _: *const u8, _: *mut Handle) -> i32 {
        match *self {}
    }
    unsafe fn release(&mut self, _: *const Handle) {
        match *self {}
    }
    unsafe fn check(&mut self, _: *const Handle) -> i32 {
        match *self {}
    }
    unsafe fn free_frames(&mut self) -> u32 {
        match *self {}
    }
    unsafe fn cancel(&mut self, _: u32) {
        match *self {}
    }
    fn peaks_present(&self) -> bool {
        match *self {}
    }
    unsafe fn peaks(&mut self, _: *const Handle, _: *mut u8, _: u32) -> i32 {
        match *self {}
    }
    fn window_step(&self) -> Option<WindowStepFn> {
        match *self {}
    }
}

impl StepStorage for NoMemory {
    fn step<C: CoreApi>(&mut self, _: &C) -> Option<Done> {
        match *self {}
    }
}
