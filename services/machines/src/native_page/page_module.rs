//! `PageModule`: the module a page's callbacks belong to, as `ModuleCallback` keeps it for a service's callback: its owner (record index + 1) and the load generation of its
//! record when the page was registered. A callback runs only through the core, as that module, and not at all once the module is gone.
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::OK;

/// The default is no module: the core refuses its calls.
#[derive(Clone, Copy, Default)]
pub struct PageModule {
    owner: u8,
    generation: u16,
}

impl PageModule {
    pub(super) const NONE: PageModule = PageModule {
        owner: 0,
        generation: 0,
    };

    /// The module in record `owner - 1` as it is loaded now.
    #[inline]
    pub fn of<C: CoreApi>(core: &C, owner: u8) -> PageModule {
        PageModule {
            owner,
            generation: core.load_generation(owner),
        }
    }

    /// Runs `f` with `args` as the module (`CoreApi::call_module_args`): false, and nothing ran, when the module is gone.
    ///
    /// # Safety
    /// `f` is code of this module that takes exactly `args.len()` words.
    #[inline(always)]
    pub(super) unsafe fn call<C: CoreApi>(
        &self,
        core: &C,
        f: *const (),
        args: &[*const u8],
    ) -> bool {
        core.call_module_args(self.owner, self.generation, f, args) == OK
    }
}
