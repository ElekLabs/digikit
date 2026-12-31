//! The calls of the sequencer service as exports of the service file (`wrapper = "builder"` in sdk/sdk.toml): a module's `init` opens the service, the loader links the import to
//! this entry, and the claim becomes the row of the calling module in the owner, which the service releases when the module unloads. A thin wrapper cannot reach the owner, so these
//! are written by hand. The owner has typed verbs only (`Sequencer::open`, `skip_tracks`, `shape_claim`, `shape_mask`, `shape_release`, `track_owner`, `on_pass`); the C ABI (raw pointers,
//! `i32` codes, the handle encoding) is here.
//!
//! The handle is the calling module's record + 1 (never 0) as a pointer, as the samples service does. A call that names a handle checks that the module running now is the one the handle
//! belongs to (`CoreApi::current_source`), so a module cannot set another module's claim.
use crate::firmware::pattern::FirmwarePattern;
use crate::firmware::steps::FirmwareSteps;
use crate::firmware::transport::FirmwareTransport;
use crate::firmware::view_page::FirmwareViewPage;
use crate::Owner as Sequencer;
use dkrt_sdk::{api, E_BUSY, E_CONTEXT, E_CONTRACT, E_FORMAT};
use dkrt_svc_rt::dkrt_abi::core_api::{CoreApi, ModuleFn};
use dkrt_svc_rt::dkrt_abi::module_callback::ModuleCallback;
use dkrt_svc_rt::dkrt_abi::provider::Status;
use dkrt_svc_rt::ImportCore;
use dkrt_svc_sequencer::MASK_BYTES;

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

/// The module a handle belongs to when it is the module that runs now: `E_CONTRACT` for a handle `open_call` never gave out (or one that its module's detach closed), `E_CONTEXT` when
/// another module runs.
fn running_consumer<C: CoreApi>(core: &C, handle: *const u8) -> Result<u8, i32> {
    match u8::try_from(handle as usize) {
        Ok(consumer) if consumer != 0 => {
            if core.current_source() == consumer {
                Ok(consumer)
            } else {
                Err(E_CONTEXT)
            }
        }
        _ => Err(E_CONTRACT),
    }
}

/// An owner call for the module the handle names, as a result code.
fn for_module<C: CoreApi>(
    core: &C,
    handle: *const u8,
    call: impl FnOnce(u8) -> Result<(), i32>,
) -> i32 {
    match running_consumer(core, handle).and_then(call) {
        Ok(()) => 0,
        Err(e) => e,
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
    for_module(core, handle, |consumer| {
        owner.skip_tracks(core, consumer, mask)
    })
}

/// `dk_sequencer_shape_claim(seq, tracks)`: see `Sequencer::shape_claim`.
fn shape_claim_call<C: CoreApi>(
    owner: &mut Sequencer,
    core: &C,
    handle: *const u8,
    tracks: u32,
) -> i32 {
    for_module(core, handle, |consumer| {
        owner.shape_claim(core, consumer, tracks)
    })
}

/// `dk_sequencer_shape_mask(seq, track, pass, mask)`: see `Sequencer::shape_mask`. `E_FORMAT` for a null mask.
///
/// # Safety
/// `mask` is null or 16 readable bytes.
unsafe fn shape_mask_call<C: CoreApi>(
    owner: &mut Sequencer,
    core: &C,
    handle: *const u8,
    track: u32,
    pass: u32,
    mask: *const u8,
) -> i32 {
    for_module(core, handle, |consumer| {
        if mask.is_null() {
            return Err(E_FORMAT);
        }
        let mut bits = [0u8; MASK_BYTES];
        bits.copy_from_slice(core::slice::from_raw_parts(mask, MASK_BYTES));
        owner.shape_mask::<_, FirmwarePattern>(core, consumer, track, pass, bits)
    })
}

/// `dk_sequencer_shape_release(seq, track)`: see `Sequencer::shape_release`.
fn shape_release_call<C: CoreApi>(
    owner: &mut Sequencer,
    core: &C,
    handle: *const u8,
    track: u32,
) -> i32 {
    for_module(core, handle, |consumer| {
        owner.shape_release(core, consumer, track)
    })
}

/// The shape of a query call: the handle and `out` are checked (`E_CONTRACT`), then `answer` gives the value, which is written to `*out`; `*out` is untouched on an error.
///
/// # Safety
/// `out` is null or a writable `u32`.
unsafe fn query_call(
    handle: *const u8,
    out: *mut u32,
    answer: impl FnOnce() -> Result<u32, Status>,
) -> i32 {
    if out.is_null() || u8::try_from(handle as usize).map_or(true, |h| h == 0) {
        return E_CONTRACT;
    }
    match answer() {
        Ok(value) => {
            *out = value;
            0
        }
        Err(e) => e,
    }
}

/// `dk_sequencer_track_owner(seq, track, &owner)`: see `Sequencer::track_owner`.
///
/// # Safety
/// `out` is null or a writable `u32`.
unsafe fn track_owner_call<C: CoreApi>(
    owner: &Sequencer,
    core: &C,
    handle: *const u8,
    track: u32,
    out: *mut u32,
) -> i32 {
    query_call(handle, out, || {
        owner.track_owner(core, track).map(u32::from)
    })
}

/// `dk_sequencer_track_length(seq, track, &len)`: see `Sequencer::track_length`.
///
/// # Safety
/// `out` is null or a writable `u32`.
unsafe fn track_length_call(
    owner: &Sequencer,
    handle: *const u8,
    track: u32,
    out: *mut u32,
) -> i32 {
    query_call(handle, out, || owner.track_length::<FirmwarePattern>(track))
}

/// `dk_sequencer_page(seq)`: the page of 16 steps the trig keys show (`Sequencer::page`), or a negative status. A handle `dk_sequencer_open` never gave out is `E_CONTRACT`.
fn page_call(owner: &Sequencer, handle: *const u8) -> i32 {
    if u8::try_from(handle as usize).map_or(true, |h| h == 0) {
        return E_CONTRACT;
    }
    match owner.page::<FirmwareViewPage>() {
        Ok(page) => i32::try_from(page).unwrap_or(i32::MAX),
        Err(e) => e,
    }
}

/// `dk_sequencer_position(seq, track, &step)`: see `Sequencer::position`.
///
/// # Safety
/// `out` is null or a writable `u32`.
unsafe fn position_call(owner: &Sequencer, handle: *const u8, track: u32, out: *mut u32) -> i32 {
    query_call(handle, out, || {
        owner.position::<FirmwarePattern, FirmwareSteps, FirmwareTransport>(track)
    })
}

/// `dk_sequencer_on_pass(seq, fn, arg)`: the pass callback of the module the handle belongs to, taken as that module's own (`ModuleCallback::capture`). `E_FORMAT` for no function.
fn on_pass_call<C: CoreApi>(
    owner: &mut Sequencer,
    core: &C,
    handle: *const u8,
    f: Option<ModuleFn>,
    arg: *mut u8,
) -> i32 {
    for_module(core, handle, |consumer| {
        let f = f.ok_or(E_FORMAT)?;
        // SAFETY: the module that runs now (the handle's) gives its own function
        let call = unsafe { ModuleCallback::capture(core, f, arg) }.ok_or(E_CONTEXT)?;
        owner.on_pass(core, consumer, call)
    })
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

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_shape_claim(seq: *mut u8, tracks: u32) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| shape_claim_call(s, &ImportCore, seq, tracks))
        .unwrap_or(E_BUSY)
}

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_shape_mask(
    seq: *mut u8,
    track: u32,
    pass: u32,
    mask: *const u8,
) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| shape_mask_call(s, &ImportCore, seq, track, pass, mask))
        .unwrap_or(E_BUSY)
}

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_shape_release(seq: *mut u8, track: u32) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| shape_release_call(s, &ImportCore, seq, track))
        .unwrap_or(E_BUSY)
}

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_track_owner(seq: *mut u8, track: u32, out: *mut u32) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| track_owner_call(s, &ImportCore, seq, track, out))
        .unwrap_or(E_BUSY)
}

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_track_length(seq: *mut u8, track: u32, out: *mut u32) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| track_length_call(s, seq, track, out))
        .unwrap_or(E_BUSY)
}

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_page(seq: *mut u8) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| page_call(s, seq))
        .unwrap_or(E_BUSY)
}

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_position(seq: *mut u8, track: u32, out: *mut u32) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| position_call(s, seq, track, out))
        .unwrap_or(E_BUSY)
}

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_on_pass(
    seq: *mut u8,
    f: Option<ModuleFn>,
    arg: *mut u8,
) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| on_pass_call(s, &ImportCore, seq, f, arg))
        .unwrap_or(E_BUSY)
}

// the entries have the types sdk/sdk.toml gives the imports
const _: api::DkSequencerOpenFn = dk_sequencer_open;
const _: api::DkSequencerSkipTracksFn = dk_sequencer_skip_tracks;
const _: api::DkSequencerShapeClaimFn = dk_sequencer_shape_claim;
const _: api::DkSequencerShapeMaskFn = dk_sequencer_shape_mask;
const _: api::DkSequencerShapeReleaseFn = dk_sequencer_shape_release;
const _: api::DkSequencerTrackOwnerFn = dk_sequencer_track_owner;
const _: api::DkSequencerOnPassFn = dk_sequencer_on_pass;
const _: api::DkSequencerTrackLengthFn = dk_sequencer_track_length;
const _: api::DkSequencerPageFn = dk_sequencer_page;
const _: api::DkSequencerPositionFn = dk_sequencer_position;

mod panel_state;
const _: api::DkSequencerLiveRecordingFn = dk_sequencer_live_recording;
const _: api::DkSequencerSelectedPatternFn = dk_sequencer_selected_pattern;
pub use panel_state::{dk_sequencer_live_recording, dk_sequencer_selected_pattern};

mod trigs;
pub use trigs::{dk_sequencer_edit_trigs, dk_sequencer_freeze_rests, dk_sequencer_trigs};

#[cfg(all(test, not(feature = "as-service-file")))]
pub(crate) mod tests;
