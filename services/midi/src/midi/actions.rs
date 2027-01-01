//! The list of the actions that a mapping can run (`dk_midi_actions`): the core's list, with the name of each module. No state of the service is read.
use super::calls::on_ui_task;
use super::Host;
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

/// The actions of the loaded modules from the `first`th on, as the core lists them, and after them the settings of modules that a control can move, at most
/// `out.len()`; the count written. No service state is read.
pub fn actions<C: CoreApi, H: Host>(
    core: &C,
    host: &H,
    first: u32,
    out: &mut [Action],
) -> Result<u32, Status> {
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
    if count < out.len() {
        count += settings(
            core,
            host,
            first.saturating_add(count as u32),
            &mut out[count..],
        )?;
    }
    Ok(count as u32)
}

/// The settings from the `first`th entry of the whole list on.
fn settings<C: CoreApi, H: Host>(
    core: &C,
    host: &H,
    first: u32,
    out: &mut [Action],
) -> Result<usize, Status> {
    let mut row = [ActionRow::EMPTY];
    let mut actions = 0;
    while core.actions(actions, &mut row)? != 0 {
        actions += 1;
    }
    let (mut at, mut count) = (actions, 0);
    let mut p = TargetId::new(0, 0);
    while count < out.len() && host.next_parameter(&mut p) {
        let to = &mut out[count];
        if !host.setting(p, &mut to.label) {
            continue;
        }
        at += 1;
        if at <= first {
            continue;
        }
        to.target = p;
        // the name of the module: as for an action of the same module
        to.module = [0; MODULE_LABEL_BYTES];
        let mut i = 0;
        while core.actions(i, &mut row)? != 0 {
            let [action] = &row;
            if action.target.module == p.module {
                module_label(core, action.owner.id(), &mut to.module);
                break;
            }
            i += 1;
        }
        count += 1;
    }
    Ok(count)
}
