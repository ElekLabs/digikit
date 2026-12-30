//! Fixture of the site relay at a task-context site (docs/plans/site-relay.md 3.12 "Contexts"): one row on `cf.project.hook.update_mirror.relay`, the entry of the BgWorker job body
//! `Project::updateMirror` (DT2 `FUN_40041b1c`). The row only counts and logs (`relay-task` and the number of calls so far, `MOD_LOG`) and answers Continue, so the job still runs through
//! the tail and the mirror update completes. The row runs in the BgWorker and may not enter the owner, so the count lives next to the row.
#![no_std]

use core::mem::MaybeUninit;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::provider::{Provider, Status};
use dkrt_svc_rt::dkrt_sdk::logk;
use dkrt_svc_rt::{Action, ImportCore, SiteFrame};

pub struct RelayTask;

impl<C: CoreApi> Provider<C> for RelayTask {
    fn start_in(_: &C, slot: &mut MaybeUninit<Self>) -> Result<(), Status> {
        slot.write(RelayTask);
        Ok(())
    }
}

static mut CALLS: u32 = 0;

/// The row: count, log, continue.
///
/// # Safety
/// `frame` is the frame of a live relay call.
#[no_mangle]
pub unsafe extern "C" fn relay_task_row(frame: *mut u32, _arg: u32) -> u32 {
    let mut frame = SiteFrame::from_raw(frame);
    CALLS += 1;
    ImportCore.log(
        logk::MOD_LOG,
        logk::L_WARN << logk::LEVEL_SHIFT,
        [
            u32::from_be_bytes(*b"rela"),
            u32::from_be_bytes(*b"y-ta"),
            u32::from_be_bytes(*b"sk\0\0"),
            0,
            CALLS,
        ],
    );
    frame.finish(Action::Continue)
}

#[no_mangle]
pub extern "C" fn relay_task_value() -> u32 {
    1
}

dkrt_svc_rt::service!(
    RelayTask,
    "relay-task",
    &[],
    parts = [],
    hooks = [("cf.project.hook.update_mirror.relay", relay_task_row)],
    fills = [],
    exports = [("relay_task_value", relay_task_value)]
);
