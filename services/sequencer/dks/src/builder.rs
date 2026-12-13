//! The calls of the sequencer service as exports of the service file (`wrapper = "builder"` in sdk/sdk.toml): a module's `init` opens the service, the loader links the import to
//! this entry, and the claim becomes the row of the calling module in the owner, which the service releases when the module unloads. A thin wrapper cannot reach the owner, so these
//! are written by hand. The owner has typed verbs only (`Sequencer::open`, `Sequencer::skip_tracks`); the C ABI (raw pointers, `i32` codes, the handle encoding) is here.
//!
//! The handle is the calling module's record + 1 (never 0) as a pointer, as the samples service does. A call that names a handle checks that the module running now is the one the handle
//! belongs to (`CoreApi::current_source`), so a module cannot set another module's claim.
use dkrt_sdk::{api, E_BUSY, E_CONTEXT, E_CONTRACT};
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::ImportCore;
use dkrt_svc_sequencer::Sequencer;

/// `dk_sequencer_open(ctx, &seq)`: the module whose context is `ctx` gets its handle. 0, `E_DECL_FULL`, `E_CONTRACT` for a null `out`, or `E_CONTEXT` when `ctx` is not the context of
/// the module that runs now; `*out` is untouched on an error.
///
/// # Safety
/// `ctx` is any pointer (the core only compares it); `out` is null or writable.
unsafe fn open_call<C: CoreApi>(
    owner: &mut Sequencer,
    core: &C,
    ctx: *const u8,
    out: *mut *mut u8,
) -> i32 {
    if out.is_null() {
        return E_CONTRACT;
    }
    match core.module_of(ctx) {
        0 => E_CONTEXT,
        consumer => match owner.open(consumer) {
            Ok(()) => {
                *out = usize::from(consumer) as *mut u8;
                0
            }
            Err(e) => e,
        },
    }
}

/// `dk_sequencer_skip_tracks(seq, mask)`: the claim of the module the handle belongs to. 0, `E_RANGE`, `E_CONTEXT` when the module that runs now is not the handle's, or `E_CONTRACT`
/// for a handle `open_call` never gave out (or one that its module's detach closed).
fn skip_tracks_call<C: CoreApi>(
    owner: &mut Sequencer,
    core: &C,
    handle: *const u8,
    mask: u32,
) -> i32 {
    let Ok(consumer) = u8::try_from(handle as usize) else {
        return E_CONTRACT;
    };
    if consumer == 0 || core.current_source() != consumer {
        return E_CONTEXT;
    }
    owner.skip_tracks(core, consumer, mask).err().unwrap_or(0)
}

/// # Safety
/// `ctx` is any pointer (the core only compares it); `out` is null or writable.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_open(ctx: *mut u8, out: *mut *mut u8) -> i32 {
    // no owner (before `init` made it or after `fini`) or it is busy: the module may call again
    crate::DK_SVC_OWNER
        .with(|s| open_call(s, &ImportCore, ctx, out))
        .unwrap_or(E_BUSY)
}

/// # Safety
/// `seq` is a handle `dk_sequencer_open` gave out, or any value (the call checks it).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_skip_tracks(seq: *mut u8, mask: u32) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| skip_tracks_call(s, &ImportCore, seq, mask))
        .unwrap_or(E_BUSY)
}

// the entries have the types sdk/sdk.toml gives the imports
const _: api::DkSequencerOpenFn = dk_sequencer_open;
const _: api::DkSequencerSkipTracksFn = dk_sequencer_skip_tracks;

#[cfg(test)]
mod tests;
