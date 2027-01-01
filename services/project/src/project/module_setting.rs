//! `dk_project_setting_put`: the module that runs saves a value in the current project alone, under its own name. `dk_settings_get` and `dk_settings_remove` find it
//! as any setting of the project; the card's settings, from which a new project starts, never hold it. The Workbench's list of settings does not learn of it.
use super::{Host, ProjectService};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::cstr_len;
use dkrt_sdk::E_CONTEXT;

/// The longest module id.
const NAME_MAX: usize = 31;

impl<H: Host> ProjectService<H> {
    /// `E_CONTEXT` outside a module, `E_SET_OFF` without a current project; the image's own refusals otherwise (`E_SET_KEY`, `E_SET_VALUE`, `E_SET_FULL`).
    pub fn module_setting_put<C: CoreApi>(&mut self, core: &C, key: &[u8], value: &[u8]) -> i32 {
        let module = core.current_source();
        if module == 0 {
            return E_CONTEXT;
        }
        // SAFETY: the record of the module that runs: its name ends with NUL
        let name = unsafe {
            let name = core.module_name(module);
            core::slice::from_raw_parts(name, cstr_len(name, NAME_MAX))
        };
        self.scope_put(name, key, value)
    }
}
