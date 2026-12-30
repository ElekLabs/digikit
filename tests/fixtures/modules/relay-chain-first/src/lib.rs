//! Fixture of the site relay's chain policy (docs/plans/site-relay.md 3.12): the first service of two with a row on the chain site `cf.menu.hook.panel_show.relay` (the entry of `panel_show`,
//! UI task). Its callback order is 100, ahead of `test/relay-chain-second`. Each call logs `relay-first` and the number of calls so far (`MOD_LOG`), so a test reads the order and the counts from
//! the log, and from the third call on it answers Consumed, which ends the chain: the second service then does not run.
#![no_std]

use core::mem::MaybeUninit;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::provider::{Provider, Status};
use dkrt_svc_rt::dkrt_sdk::logk;
use dkrt_svc_rt::{Action, ImportCore, SiteFrame};

/// The call from which this service ends the chain.
pub const STOP_FROM: u32 = 3;

/// The owner has no state: the count lives next to the row, which runs in the UI task and may not enter the owner.
pub struct RelayChainFirst;

impl<C: CoreApi> Provider<C> for RelayChainFirst {
    fn start_in(_: &C, slot: &mut MaybeUninit<Self>) -> Result<(), Status> {
        slot.write(RelayChainFirst);
        Ok(())
    }
}

static mut CALLS: u32 = 0;

/// The row: count, log, and end the chain from `STOP_FROM` on.
///
/// # Safety
/// `frame` is the frame of a live relay call.
#[no_mangle]
pub unsafe extern "C" fn relay_chain_first_row(frame: *mut u32, _arg: u32) -> u32 {
    let mut frame = SiteFrame::from_raw(frame);
    CALLS += 1;
    ImportCore.log(
        logk::MOD_LOG,
        logk::L_WARN << logk::LEVEL_SHIFT,
        [
            u32::from_be_bytes(*b"rela"),
            u32::from_be_bytes(*b"y-fi"),
            u32::from_be_bytes(*b"rst\0"),
            0,
            CALLS,
        ],
    );
    frame.finish(if CALLS >= STOP_FROM {
        Action::Consumed(0)
    } else {
        Action::Continue
    })
}

#[no_mangle]
pub extern "C" fn relay_chain_first_value() -> u32 {
    1
}

dkrt_svc_rt::service!(
    RelayChainFirst,
    "relay-chain-first",
    &[],
    parts = [],
    hooks = [("cf.menu.hook.panel_show.relay", relay_chain_first_row)],
    fills = [],
    exports = [("relay_chain_first_value", relay_chain_first_value)]
);
