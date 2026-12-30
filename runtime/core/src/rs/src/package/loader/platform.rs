//! The capabilities of the image the loader runs on.
use super::{Images, Loader, Registry};
use crate::package::lifecycle::PlatformSet;
use dkrt_abi::package_platform::PackagePlatform;

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// What the image offers a package's needs of the core: the runtime and its built-in services and the platform modules of the image's `platform_set` (`PlatformSet::read`).
    pub(crate) fn platform_set(&self) -> PlatformSet {
        // SAFETY: `info` of a platform answers null or the address of a readable table of its own count
        unsafe { PlatformSet::read(&self.p) }
    }

    /// The runtime id of the device (`[digikit] id` of its device file): the hooks and slots of a table that name another are not this device's.
    pub(crate) fn device_id(&self) -> u32 {
        self.p.device_id()
    }

    /// The rows of the platform table `name` as the image binds it (`None`: the image has no such table): a `table:` limit of a service pool.
    pub(crate) fn table_capacity(&self, name: u32) -> Option<u32> {
        self.p.table_capacity(name)
    }

    /// The size of the module arena.
    pub(crate) fn arena_bytes(&self) -> u32 {
        self.m.arena_bytes()
    }

    /// The DSP instructions per block that the device has to give the machines and effects of the modules.
    pub(crate) fn dsp_headroom(&self) -> u32 {
        self.p.dsp_headroom()
    }
}
