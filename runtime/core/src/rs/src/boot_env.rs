//! What the boot (`boot::run`) asks of the system besides the platform: the steps that read the firmware's RAM, the stores and the intro screen, or reach the loader and the
//! lifecycle of the device. `RealBootEnv` is the device's; a host test gives the same steps over a fake card and its own loader (`loader/tests/host_boot_env.rs`).

use crate::fault;
use crate::hooks;
use crate::level::PackageStatus;
use crate::memory::{boot_memory, FirmwareHeap, MemoryRefusal};
use crate::platform::RealPlatform;
use crate::restart_note::Settled;
use crate::stage1::{self, PackagePlacer, Placer, Stage1, StoreSource, PACKAGE_PATH};
use crate::state::DKRT_STAGE;
use core::cell::{Cell, RefCell};
use core::ptr::addr_of_mut;
use dkrt_abi::boot_paths::BootPaths;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::platform::Platform;
use dkrt_sdk::sel::Record;

/// The steps of the boot that depend on where it runs. The order and the decisions between them are `boot::run`'s.
pub(crate) trait BootEnv {
    type P: Platform;

    /// The platform of the boot: the selection record, the card and the boot counter go through it. `boot::run` asks for it at each use and keeps no reference across the steps below, which
    /// may borrow the loader that owns the platform on the host.
    fn platform(&self) -> &Self::P;
    /// The settings record into RAM.
    unsafe fn settings_load(&self);
    /// Read the outcome of the restart the boot's record marks (`restart_note::settle`), clearing the mark in `rec`; the boot reports it once the clear is on the card.
    unsafe fn settle_restart(&self, rec: &mut Record) -> Option<Settled>;
    /// The probe word of the keep area (RAM that survives a restart).
    unsafe fn keep_probe(&self);
    /// The keep area's crash record of the boot before: logged and cleared; true when there was one.
    unsafe fn crash_at_boot(&self) -> bool;
    /// The last step of a boot that ran: zero the firmware heap's free blocks (`memory::heap_scrub`), so that the singletons the firmware builds next read as on a stock
    /// boot. Nothing in a fake.
    unsafe fn scrub_heap(&self) {}
    /// Claim the runtime's memory (the module arena and the system package block) and set up the arena. An `Err` leaves both empty: stage 1 then has no room, and the boot is core-only.
    unsafe fn claim_memory(&self) -> Result<(), MemoryRefusal>;
    /// Stage 1: find the system package on the card, place it in the package block and check that the resident table fits it. What it found is the one input of the level
    /// decision that is not read from the record, the key or the crash records. A package that is not `Ok` is not left placed.
    unsafe fn load_package(&self) -> PackageStatus;
    /// The package block the placed package lives in (`lo..hi`), for the host directory the core fills before it starts the package; `None` when no package is placed.
    unsafe fn package_extent(&self) -> Option<(u32, u32)>;
    /// Give the placed package the resident table and take its hooks (`stage1::start`). Only after `load_package` gave `Ok`, and only when the level runs the package.
    /// False when the package gave no hooks: the boot then runs core-only.
    unsafe fn start_package(&self) -> bool;
    /// The placed package is not going to run this boot (core-only by crashes, or it gave no hooks): the package is forgotten (its block stays claimed for this boot). Harmless when nothing was placed.
    unsafe fn abandon_package(&self);
    /// A safe boot: the installer writes nothing.
    unsafe fn set_safe(&self);
    /// Read the file of each selected module and keep its header table for the boot's graph. `rec` is the head record, `selection` the paths of the whole selection (past the head's too).
    unsafe fn read_tables(&self, rec: &Record, selection: &BootPaths);
    /// Search the card for the providers the selection `count` modules long needs, from the kept tables.
    unsafe fn find_providers(&self, count: usize);
    /// The package manager's load of the selection.
    unsafe fn load(&self, rec: &Record, selection: &BootPaths);
}

/// The device's boot: the real platform, the loader and the lifecycle of the image. `placed` is stage 1's result for `start_package`: the entry of the package and the
/// resident table minor it was built against.
pub(crate) struct RealBootEnv {
    placed: Cell<Option<(DevAddr, u16)>>,
    /// The placer of stage 1: it keeps the package's block, so that the boot can abandon the package (`abandon_package`) after stage 1 is done.
    placer: RefCell<PackagePlacer<FirmwareHeap>>,
}

impl RealBootEnv {
    pub(crate) const fn new() -> RealBootEnv {
        RealBootEnv {
            placed: Cell::new(None),
            placer: RefCell::new(PackagePlacer::new()),
        }
    }
}

impl BootEnv for RealBootEnv {
    type P = RealPlatform;

    fn platform(&self) -> &RealPlatform {
        &crate::platform::PLATFORM
    }
    unsafe fn settings_load(&self) {
        crate::settings::load()
    }
    unsafe fn settle_restart(&self, rec: &mut Record) -> Option<Settled> {
        crate::restart_note::settle(&crate::platform::PLATFORM, rec)
    }
    unsafe fn keep_probe(&self) {
        fault::keep_probe()
    }
    unsafe fn crash_at_boot(&self) -> bool {
        fault::at_boot()
    }
    unsafe fn scrub_heap(&self) {
        #[cfg(not(test))]
        crate::memory::scrub_firmware_heap();
    }
    unsafe fn claim_memory(&self) -> Result<(), MemoryRefusal> {
        crate::memory::claim_for_device()?;
        crate::memory::claim_relay_pool();
        crate::arena::init();
        Ok(())
    }
    unsafe fn load_package(&self) -> PackageStatus {
        let chunk = &mut (*addr_of_mut!(DKRT_STAGE)).0;
        let mut placer = self.placer.borrow_mut();
        let mut stage1 = Stage1::new(StoreSource::new(PACKAGE_PATH), &mut *placer, chunk);
        let status = stage1.load_checked(&crate::resident::TABLE, boot_memory());
        self.placed.set(stage1.placed());
        status
    }
    unsafe fn package_extent(&self) -> Option<(u32, u32)> {
        self.placer.borrow().extent()
    }
    unsafe fn start_package(&self) -> bool {
        let Some((entry, built_minor)) = self.placed.get() else {
            return false;
        };
        match stage1::start(entry, &crate::resident::TABLE) {
            Some(hooks) => match hooks::admit(hooks, built_minor) {
                Ok(()) => {
                    hooks::install(hooks, built_minor);
                    true
                }
                Err(why) => {
                    crate::state::log_at(
                        dkrt_sdk::logk::L_ERROR as u32,
                        why.as_ptr(),
                        built_minor as u32,
                    );
                    false
                }
            },
            None => false,
        }
    }
    unsafe fn abandon_package(&self) {
        self.placer.borrow_mut().abandon();
        self.placed.set(None);
    }
    unsafe fn set_safe(&self) {
        hooks::boot_safe()
    }
    unsafe fn read_tables(&self, rec: &Record, selection: &BootPaths) {
        hooks::boot_read_tables(rec, selection)
    }
    unsafe fn find_providers(&self, count: usize) {
        hooks::boot_find_providers(count)
    }
    unsafe fn load(&self, rec: &Record, selection: &BootPaths) {
        hooks::boot_load(rec, selection)
    }
}

#[cfg(test)]
mod tests;
