//! The package's [`RemovedModules`]: in its region of the RAM a soft reset keeps (`dkrt_abi::keep_layout`). Its writers are the live job (a load that was queued, an unload that happened), the selection a boot loads and the DIGIKIT menu's save of the selection (an untick or a tick, also in safe mode); a service reads it (`CoreApi::module_removed`). UI task only.
#[cfg(not(test))]
use crate::package::resident::platform::PLATFORM;
use dkrt_abi::boot_paths::BootPaths;
use dkrt_abi::keep_layout;
#[cfg(not(test))]
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::removed_modules::RemovedModules;
#[cfg(test)]
use dkrt_abi::ui_task::UiTask;
use dkrt_sdk::SEL_PATH;

const _: () =
    assert!(core::mem::size_of::<RemovedModules>() <= keep_layout::REMOVED_MODULES.bytes as usize);

/// Where the set is on this device. The keep area's base comes from the device's profile, which the package finds by the device's id; `None` for a device it has no profile of.
#[cfg(not(test))]
fn at() -> Option<u32> {
    let id = PLATFORM.device_id();
    dkrt_abi::profiles::ALL
        .iter()
        .find(|profile| profile.id == id)
        .map(|profile| profile.keep_base + keep_layout::REMOVED_MODULES.at)
}

/// Run `verb` on the set; a change is given to RAM. Without a place for the set nothing is removed.
#[cfg(not(test))]
unsafe fn change(verb: impl FnOnce(&mut RemovedModules) -> bool) {
    let Some(at) = at() else { return };
    if verb(&mut *(at as usize as *mut RemovedModules)) {
        PLATFORM.flush(at, core::mem::size_of::<RemovedModules>() as u32);
    }
}

#[cfg(not(test))]
unsafe fn ask(path: &[u8]) -> bool {
    at().is_some_and(|at| (*(at as usize as *const RemovedModules)).holds(path))
}

/// The host tests have no keep area: this stands for it. A test that uses it holds the package's test lock.
#[cfg(test)]
pub(crate) static KEPT: UiTask<core::cell::UnsafeCell<RemovedModules>> =
    UiTask::new(core::cell::UnsafeCell::new(RemovedModules::new()));

#[cfg(test)]
unsafe fn change(verb: impl FnOnce(&mut RemovedModules) -> bool) {
    verb(&mut *KEPT.get().get());
}

#[cfg(test)]
unsafe fn ask(path: &[u8]) -> bool {
    (*KEPT.get().get()).holds(path)
}

/// The removals count for `project` from now on (`RemovedModules::open_for`).
pub(crate) unsafe fn open_for(project: u32) {
    change(|set| set.open_for(project))
}

/// Was the module of `path` removed?
pub(crate) unsafe fn holds(path: &[u8]) -> bool {
    ask(path)
}

/// The user unloaded or unticked the module of `path`.
pub(crate) unsafe fn remove(path: &[u8]) {
    change(|set| set.remove(path))
}

/// The user loaded or ticked the module of `path`.
pub(crate) unsafe fn add(path: &[u8]) {
    change(|set| set.add(path))
}

/// The selection this boot loads is what the user asks for, also when it was written where nothing else is heard (a host's SELECT).
pub(crate) unsafe fn selected(paths: &BootPaths) {
    for k in 0..paths.count() {
        if let Some(path) = paths.path(k) {
            add(core::slice::from_raw_parts(path, SEL_PATH));
        }
    }
}

/// A row of MODULES that the menu saved as changed.
pub(crate) unsafe fn edited(path: &[u8], ticked: bool) {
    if ticked {
        add(path)
    } else {
        remove(path)
    }
}

#[cfg(test)]
mod tests;
