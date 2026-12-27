//! What the loader needs of the file store, the arena and the module entry, as the trait [`Images`] (docs/plans/runtime-and-services.md section 13.2, R12-3a). The real type
//! calls the store, the arena and the module entry; the fakes of the host tests log the calls. One real implementation, so there is no `dyn`.

use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::module::Ctx;

/// A staged file: `size` bytes at `ptr`, valid until the next `stage`.
#[derive(Clone, Copy)]
pub struct Staged {
    pub ptr: *const u8,
    pub size: u32,
    /// The content hash of the file (the first four bytes of the store entry's hash slot, big endian); 0 when the images do not know it.
    pub hash: u32,
}

/// An arena block: the host pointer to write through, and the device address the module sees (the same value on the device).
#[derive(Clone, Copy)]
pub struct Block {
    pub ptr: *mut u8,
    pub addr: DevAddr,
}

/// Where a module's bytes come from and where they go: the file store, the runtime's import table, the arena and the calls into module code.
pub trait Images {
    /// Read the file at the NUL-terminated store `path` into the staging buffer. Errors are the loader's result codes (`E_NOT_FOUND`, `E_SHA`, ...).
    unsafe fn stage(&mut self, path: *const u8) -> Result<Staged, i32>;
    /// A block of at least `n` bytes; `None` when none fits.
    unsafe fn alloc(&mut self, n: u32) -> Option<Block>;
    /// A block of at least `n` bytes for short-lived use (placed at the top of the arena); `None` when none fits. A fake without an arena shape gives `alloc`'s block.
    unsafe fn alloc_tail(&mut self, n: u32) -> Option<Block> {
        self.alloc(n)
    }
    unsafe fn free(&mut self, addr: DevAddr);
    /// The size of the arena those blocks come from, as its owner says it.
    fn arena_bytes(&self) -> u32;
    /// The address of the import `name` (NUL-terminated), 0 when the runtime has none (`import_addr`).
    unsafe fn import_addr(&mut self, name: *const u8) -> u32;
    /// The address of the service-only import `name` (`SVC_IMPORTS`: the `dkc_*` of interface C, `dk_provider_declare_row`, `dkc_panic`), 0 when there is none. The loader
    /// asks only for a file of role 1, after `import_addr`.
    unsafe fn svc_import_addr(&mut self, _name: *const u8) -> u32 {
        0
    }
    /// The module whose absence leaves the import `name` without an address (`import_needs`).
    unsafe fn import_needs(&mut self, name: *const u8) -> Option<&'static str>;
    /// The files of the store whose path starts with `prefix` (NUL-terminated), in path order, at most `max` into `out`: the count, or a negative code (`E_BUSY`).
    unsafe fn list(
        &mut self,
        prefix: *const u8,
        out: *mut dkrt_sdk::DkrtStoreEntry,
        max: u32,
    ) -> i32;
    /// Call `init` of module record `rec` (the address `init` in module memory) with its context; its result.
    /// The address range of the package image loaded at `base` (`size` bytes): the extent a provider row and its part tables must lie in. The device's is the image itself; a host
    /// test's rows are statics of the test binary, so its fakes answer the whole address space.
    fn image_extent(&mut self, base: u32, size: u32) -> core::ops::Range<usize> {
        base as usize..(base as usize).saturating_add(size as usize)
    }
    unsafe fn enter_init(&mut self, rec: usize, init: u32, ctx: *const Ctx) -> i32;
    unsafe fn enter_fini(&mut self, rec: usize, fini: u32, ctx: *const Ctx);
}

/// The store, the arena and the module entry of the device.
pub struct RealImages;

/// The images of the loader static: the device's, and in host tests the cleanup tests' wrapper that checks the order of the take-down.
#[cfg(not(test))]
pub(crate) type DeviceImages = RealImages;
#[cfg(not(test))]
pub(crate) const DEVICE_IMAGES: DeviceImages = RealImages;
#[cfg(test)]
pub(crate) type DeviceImages = crate::package::fake_checked_images::CheckedImages;
#[cfg(test)]
pub(crate) const DEVICE_IMAGES: DeviceImages = crate::package::fake_checked_images::CheckedImages;

impl Images for RealImages {
    unsafe fn stage(&mut self, path: *const u8) -> Result<Staged, i32> {
        let found = crate::package::resident::store::find(path)?;
        let r = crate::package::resident::store::load_to_stage(&found);
        if r != dkrt_sdk::OK {
            return Err(r);
        }
        Ok(Staged {
            ptr: crate::package::resident::store::stage() as *const u8,
            size: found.size,
            hash: u32::from_be_bytes([found.sha[0], found.sha[1], found.sha[2], found.sha[3]]),
        })
    }
    unsafe fn list(
        &mut self,
        prefix: *const u8,
        out: *mut dkrt_sdk::DkrtStoreEntry,
        max: u32,
    ) -> i32 {
        crate::package::resident::store::list(prefix, out, max)
    }
    unsafe fn alloc(&mut self, n: u32) -> Option<Block> {
        let a = crate::package::resident::arena::alloc(n);
        if a.is_null() {
            None
        } else {
            Some(Block {
                ptr: a.ptr(),
                addr: a,
            })
        }
    }
    unsafe fn alloc_tail(&mut self, n: u32) -> Option<Block> {
        let a = crate::package::resident::arena::alloc_tail(n);
        if a.is_null() {
            None
        } else {
            Some(Block {
                ptr: a.ptr(),
                addr: a,
            })
        }
    }
    fn arena_bytes(&self) -> u32 {
        crate::package::resident::arena::size()
    }

    unsafe fn free(&mut self, addr: DevAddr) {
        crate::package::resident::arena::free(addr);
    }
    // host tests link no device imports (as `platform.rs`): the real loader of the cleanup tests resolves none
    unsafe fn import_addr(&mut self, name: *const u8) -> u32 {
        #[cfg(test)]
        {
            let _ = name;
            0
        }
        #[cfg(not(test))]
        crate::package::imports::import_addr(name)
    }
    unsafe fn svc_import_addr(&mut self, name: *const u8) -> u32 {
        crate::package::svc_imports::svc_import_addr(name)
    }
    unsafe fn import_needs(&mut self, name: *const u8) -> Option<&'static str> {
        #[cfg(test)]
        {
            let _ = name;
            None
        }
        #[cfg(not(test))]
        crate::package::imports::import_needs(name)
    }
    unsafe fn enter_init(&mut self, rec: usize, init: u32, ctx: *const Ctx) -> i32 {
        let call: unsafe extern "C" fn(*const Ctx) -> i32 = dkrt_abi::dev_fn!(init);
        crate::package::resident::dlog::call_init(rec, call, ctx)
    }
    unsafe fn enter_fini(&mut self, rec: usize, fini: u32, ctx: *const Ctx) {
        #[cfg(test)]
        {
            let _ = ctx;
            crate::package::cleanup_tests::fini(rec, fini);
        }
        #[cfg(not(test))]
        {
            let call: unsafe extern "C" fn(*const Ctx) = dkrt_abi::dev_fn!(fini);
            crate::package::resident::dlog::call_fini(rec, call, ctx);
        }
    }
}
