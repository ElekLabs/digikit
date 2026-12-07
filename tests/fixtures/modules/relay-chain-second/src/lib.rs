//! Fixture of the site relay's chain policy (docs/plans/site-relay.md 3.12): the second service of two with a row on the chain site `cf.menu.hook.panel_show.relay`, callback order 200, behind
//! `test/relay-chain-first`. Each call logs `relay-second` and the number of calls so far (`MOD_LOG`) and lets the walk go on.
#![no_std]

use core::mem::MaybeUninit;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::provider::{Provider, Status};
use dkrt_svc_rt::dkrt_sdk::logk;
use dkrt_svc_rt::{Action, ImportCore, SiteFrame};

/// The owner has no state: the count lives next to the row, which runs in the UI task and may not enter the owner.
pub struct RelayChainSecond;

impl<C: CoreApi> Provider<C> for RelayChainSecond {
    fn start_in(_: &C, slot: &mut MaybeUninit<Self>) -> Result<(), Status> {
        slot.write(RelayChainSecond);
        Ok(())
    }
}

static mut CALLS: u32 = 0;

/// The row: count and log.
///
/// # Safety
/// `frame` is the frame of a live relay call.
#[no_mangle]
pub unsafe extern "C" fn relay_chain_second_row(frame: *mut u32, _arg: u32) -> u32 {
    let mut frame = SiteFrame::from_raw(frame);
    CALLS += 1;
    ImportCore.log(
        logk::MOD_LOG,
        logk::L_WARN << logk::LEVEL_SHIFT,
        [
            u32::from_be_bytes(*b"rela"),
            u32::from_be_bytes(*b"y-se"),
            u32::from_be_bytes(*b"cond"),
            0,
            CALLS,
        ],
    );
    frame.finish(Action::Continue)
}

#[no_mangle]
pub extern "C" fn relay_chain_second_value() -> u32 {
    2
}

dkrt_svc_rt::service!(
    RelayChainSecond,
    "relay-chain-second",
    &[],
    parts = [],
    hooks = [("cf.menu.hook.panel_show.relay", relay_chain_second_row)],
    fills = [],
    exports = [("relay_chain_second_value", relay_chain_second_value)]
);
