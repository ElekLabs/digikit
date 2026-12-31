//! The list of the actions that a mapping can run (`dk_midi_actions`): the core's list, with the name of each module. No state of the service is read.
use super::calls::on_ui_task;
use dkrt_abi::binding::{ActionRow, TargetId};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::copy;
use dkrt_abi::module_label::{module_label, MODULE_LABEL_BYTES};
use dkrt_abi::provider::Status;
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;

/// One action of a loaded module (`dk_midi_action`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Action {
    pub target: TargetId,
    pub label: [u8; ACTION_LABEL_BYTES],
    pub module: [u8; MODULE_LABEL_BYTES],
}

const _: () = assert!(core::mem::size_of::<Action>() == 64);

/// The actions of the loaded modules from the `first`th on, as the core lists them, at most `out.len()`; the count written. No service state is read.
pub fn actions<C: CoreApi>(core: &C, first: u32, out: &mut [Action]) -> Result<u32, Status> {
    on_ui_task(core)?;
    let mut count = 0;
    let mut row = [ActionRow::EMPTY];
    while let Some(to) = out.get_mut(count) {
        if core.actions(first.saturating_add(count as u32), &mut row)? == 0 {
            break;
        }
        let [action] = &row;
        to.target = action.target;
        // SAFETY: two arrays of the label's size
        unsafe {
            copy(
                to.label.as_mut_ptr(),
                action.label.as_ptr(),
                ACTION_LABEL_BYTES,
            )
        };
        module_label(core, action.owner.id(), &mut to.module);
        count += 1;
    }
    Ok(count as u32)
}
