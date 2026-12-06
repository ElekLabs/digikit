//! The mute call of the sequencer service as an export of the service file (`wrapper = "builder"` in sdk/sdk.toml): a module's `init` calls it, the loader links it to this entry, and
//! the mute becomes a claim of the calling module in the owner (`Sequencer::track_mute_call`), which the service lifts when the module unloads. A thin wrapper cannot reach the owner,
//! so this one is written by hand.
use dkrt_sdk::{api, E_CONTEXT};
use dkrt_svc_rt::ImportCore;

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_track_mute(ctx: *mut u8, track: u32, muted: u32) -> i32 {
    // no owner (before `init` made it or after `fini`): the call is outside the service's life
    crate::DK_SVC_OWNER
        .with(|s| s.track_mute_call(&ImportCore, ctx, track, muted))
        .unwrap_or(E_CONTEXT)
}

// the entry has the type sdk/sdk.toml gives the import
const _: api::DkSequencerTrackMuteFn = dk_sequencer_track_mute;
