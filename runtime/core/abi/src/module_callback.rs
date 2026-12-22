//! `ModuleCallback`: a callback of a module that a service keeps and fires later. The service decides when and which callback runs; the core enters the module (`CoreApi::call_module`),
//! so the module is the running source inside it: its logs and builder calls carry its name, and a crash in it is blamed on it. A service never calls a module's function pointer itself.
//!
//! Callbacks run on a task, never from an interrupt hook: a hook queues the call and a tick fires it. A service that drops a module's state when the module detaches drops its callbacks too:
//! the core refuses a callback whose module is no longer loaded (`E_NOT_FOUND`) instead of jumping into freed code. A callback also holds the load generation of its owner's record
//! (`CoreApi::load_generation`) from the time it was made: when another file is loaded into that record the generations differ and the core refuses the callback, so a module that
//! took the slot of the one that gave it never runs the earlier module's code. The generation is a `u16` that wraps: the refusal fails only if the record took 65536 more files
//! while the callback was kept.
use crate::core_api::{CoreApi, ModuleFn};
use crate::dev_addr::DevAddr;

/// One callback of a module: its owner (the record index + 1), the load generation of the owner's record when it was made, the function and the argument the module gave.
#[derive(Clone, Copy)]
pub struct ModuleCallback {
    owner: u8,
    generation: u16,
    /// The device address of the function: it becomes a function pointer only when the callback runs, so a table that names an address is read with no function behind it.
    f: DevAddr,
    arg: *mut u8,
}

impl ModuleCallback {
    /// The callback `f(arg, index)` of the module that is running now (`CoreApi::current_source`): the call a module makes to hand a service its callback, such as a builder call
    /// in `init`. `None` outside module code, where no module owns it.
    ///
    /// # Safety
    /// `f` is code of the module that is running now, as a module passes its own callback.
    pub unsafe fn capture<C: CoreApi>(
        core: &C,
        f: ModuleFn,
        arg: *mut u8,
    ) -> Option<ModuleCallback> {
        ModuleCallback::of(core, core.current_source(), f, arg)
    }

    /// The callback `f(arg, index)` of module `owner`, for code that holds the owner but runs outside the module, such as a record applied when the module loads: the file now in
    /// the owner's record is the one that gave the callback. `None` for owner 0.
    ///
    /// # Safety
    /// `f` is code of the module `owner` that is loaded now.
    pub unsafe fn of<C: CoreApi>(
        core: &C,
        owner: u8,
        f: ModuleFn,
        arg: *mut u8,
    ) -> Option<ModuleCallback> {
        ModuleCallback::at(core, owner, DevAddr::of_code(f as *const ()), arg)
    }

    /// The callback of module `owner` at the device address `f`, as a table of the module names it (a record applied when the module loads).
    ///
    /// # Safety
    /// `f` is the address of code of the module `owner` that is loaded now, with the signature of `ModuleFn`.
    pub unsafe fn at<C: CoreApi>(
        core: &C,
        owner: u8,
        f: DevAddr,
        arg: *mut u8,
    ) -> Option<ModuleCallback> {
        if owner == 0 {
            None
        } else {
            Some(ModuleCallback {
                owner,
                generation: core.load_generation(owner),
                f,
                arg,
            })
        }
    }

    /// The module the callback belongs to (record index + 1; never 0).
    pub fn owner(&self) -> u8 {
        self.owner
    }

    /// The address of the callback (for a listing or a test; it cannot be called from here).
    pub fn address(&self) -> DevAddr {
        self.f
    }

    /// The argument the module gave.
    pub fn arg(&self) -> *mut u8 {
        self.arg
    }

    /// Run the callback with `index` as the module that owns it (`CoreApi::call_module`): `OK`, or `E_NOT_FOUND` when that module is not loaded or another file was loaded into its record since the callback was made (nothing ran). On a task only.
    pub fn call<C: CoreApi>(&self, core: &C, index: u32) -> i32 {
        // SAFETY: the core runs `f` only while its owner is loaded at the generation the callback was made in.
        unsafe { core.call_module(self.owner, self.generation, self.f.to_fn(), self.arg, index) }
    }
}
