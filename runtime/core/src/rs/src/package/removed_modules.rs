//! The package's [`RemovedModules`]: in the RAM a soft reset keeps, above the crash record and below the RAM probe (`fault.rs`). Its writers are the live job (an unload or a
//! load that was queued) and the DIGIKIT menu's save of the selection (an untick or a tick, also in safe mode); a service reads it (`CoreApi::module_removed`). UI task only.
#[cfg(not(test))]
use crate::package::resident::platform::PLATFORM;
#[cfg(not(test))]
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::removed_modules::RemovedModules;

/// Where the set sits in the keep area: the crash record ends below 0x300, the probe word is at 0xf00.
const KEEP_AT: u32 = 0xd00;
#[cfg(not(test))]
const BYTES: u32 = core::mem::size_of::<RemovedModules>() as u32;
const _: () = assert!(KEEP_AT as usize + core::mem::size_of::<RemovedModules>() <= 0xf00);

/// Where the set is on this device. The keep area's base comes from the device's profile, which the package finds by the device's id; `None` for a device it has no profile of.
#[cfg(not(test))]
unsafe fn at() -> Option<u32> {
    let id = PLATFORM.device_id();
    dkrt_abi::profiles::ALL
        .iter()
        .find(|profile| profile.id == id)
        .map(|profile| profile.keep_base + KEEP_AT)
}

/// Run `change` on the set and give its memory to RAM. Without a place for it, `change` runs on a set that is dropped at once.
#[cfg(not(test))]
unsafe fn with<R>(change: impl FnOnce(&mut RemovedModules) -> R) -> R {
    let Some(at) = at() else {
        return change(&mut RemovedModules::new());
    };
    let answer = change(&mut *(at as usize as *mut RemovedModules));
    PLATFORM.flush(at, BYTES);
    answer
}

/// The host tests have no keep area: the set is tested on its own.
#[cfg(test)]
unsafe fn with<R>(change: impl FnOnce(&mut RemovedModules) -> R) -> R {
    change(&mut RemovedModules::new())
}

/// Was the module of `path` removed while `project` was open?
pub(crate) unsafe fn removed(project: u32, path: &[u8]) -> bool {
    with(|set| set.removed(project, path))
}

/// The user unloaded or unticked the module of `path`.
pub(crate) unsafe fn remove(path: &[u8]) {
    with(|set| set.remove(path))
}

/// The user loaded or ticked the module of `path`.
pub(crate) unsafe fn add(path: &[u8]) {
    with(|set| set.add(path))
}

/// A row of MODULES that the menu saved as changed.
pub(crate) unsafe fn edited(path: &[u8], ticked: bool) {
    if ticked {
        add(path)
    } else {
        remove(path)
    }
}
