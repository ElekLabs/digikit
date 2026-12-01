//! The capabilities of the flashed image: what a platform need (`NEEDS` bit 1, a module's `requires` of a platform module) is met by, and the floor a service need on the runtime
//! is met by (docs/plans/extensibility.md section 8). One list of `(name hash, version)`: `runtime` at the runtime's version and the services built into the image, then the
//! platform modules the image lists in its `platform_set` entry, each at the version it was applied.
//!
//! The `platform_set` entry of the image's info table (`patchkit apply` writes it) is a data table of words: the count `n`, then `n` pairs of the `name_hash` of a platform module id
//! (`core/usb-bulk`) and its packed version. An image without the entry has the runtime and its built-in services only, so a need of a platform module is unmet there.
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_lifecycle::Api;

/// The most capabilities: the names of `HANDLE_SERVICES`, the platform modules of an image and room.
const PLATFORM_MAX: usize = 32;

/// The capabilities of the image, as the package graph meets the needs of the core with them.
pub struct PlatformSet {
    apis: [Api; PLATFORM_MAX],
    n: usize,
}

impl PlatformSet {
    /// The runtime and the services built into it, all at the runtime's version: what an image without a `platform_set` entry offers.
    pub fn runtime() -> PlatformSet {
        let mut c = PlatformSet {
            apis: [Api::new(0, 0); PLATFORM_MAX],
            n: 0,
        };
        let version = dkrt_sdk::RUNTIME_VERSION;
        for name in dkrt_sdk::records::HANDLE_SERVICES {
            c.add(dkheader::name_hash(name), version);
        }
        c
    }

    /// The capabilities of the image behind `platform`: [`PlatformSet::runtime`] and the entries of its `platform_set`.
    ///
    /// # Safety
    /// `platform.info` returns null or the address of a readable table of its own count.
    pub unsafe fn read<P: PackagePlatform>(platform: &P) -> PlatformSet {
        let mut set = PlatformSet::runtime();
        let entry = platform.info(dkheader::name_hash("platform_set"));
        if !entry.is_null() {
            set.add_entry(entry);
        }
        set
    }

    /// The pairs of a `platform_set` entry at `words`: the count, then (name hash, version) for each. More than fit are dropped from the end.
    ///
    /// # Safety
    /// `words` is the address of a readable entry of its own count.
    unsafe fn add_entry(&mut self, words: *const u32) {
        let count = core::ptr::read_volatile(words) as usize;
        let mut i = 0;
        while i < count && self.n < PLATFORM_MAX {
            let name = core::ptr::read_volatile(words.add(1 + 2 * i));
            let version = core::ptr::read_volatile(words.add(2 + 2 * i));
            self.add(name, version);
            i += 1;
        }
    }

    fn add(&mut self, name: u32, version: u32) {
        if self.n < PLATFORM_MAX {
            self.apis[self.n] = Api::new(name, version);
            self.n += 1;
        }
    }

    /// The capabilities, as the graph takes them.
    pub fn apis(&self) -> &[Api] {
        &self.apis[..self.n]
    }
}

#[cfg(test)]
mod tests;
