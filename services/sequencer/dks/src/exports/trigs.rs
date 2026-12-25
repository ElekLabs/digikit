//! The three calls of the trig edit as exports of the service file (`dk_sequencer_trigs`, `dk_sequencer_edit_trigs`, `dk_sequencer_freeze_rests`): the C ABI (raw pointers, the two plain structs of <dk/platform/trig_edit.h>, `i32` codes) over the owner's verbs
//! `Sequencer::trigs`, `edit_trigs` and `freeze_rests`. The rules (owner, length, the pattern that plays, the steps that change) are the owner's.
use super::*;
use crate::firmware::pattern::FirmwareTrigs;
use crate::firmware::transport::FirmwareTransport;
use dkrt_svc_sequencer::{PatternFields, PatternTrigs, Transport, TrigEdit};

/// The bytes of `dk_trig_state` and of `dk_trig_edit`: two and three masks of 16 bytes.
const STATE_BYTES: usize = 2 * MASK_BYTES;
const EDIT_BYTES: usize = 3 * MASK_BYTES;

/// `dk_sequencer_trigs(seq, track, &state)`: see `Sequencer::trigs`. A handle `dk_sequencer_open` gave out and a non-null `out` (`E_CONTRACT`), as the other queries; any module's handle reads.
///
/// # Safety
/// `out` is null or 32 writable bytes.
unsafe fn trigs_call<F: PatternFields, G: PatternTrigs>(
    owner: &Sequencer,
    handle: *const u8,
    track: u32,
    out: *mut u8,
) -> i32 {
    if out.is_null() || u8::try_from(handle as usize).map_or(true, |h| h == 0) {
        return E_CONTRACT;
    }
    match owner.trigs::<F, G>(track) {
        Ok(trigs) => {
            let (trig, muted) = trigs.masks();
            let out = core::slice::from_raw_parts_mut(out, STATE_BYTES);
            out[..MASK_BYTES].copy_from_slice(&trig);
            out[MASK_BYTES..].copy_from_slice(&muted);
            0
        }
        Err(e) => e,
    }
}

/// `dk_sequencer_edit_trigs(seq, track, &edit)`: see `Sequencer::edit_trigs`. `E_FORMAT` for a null `edit` and for a step in two of its masks.
///
/// # Safety
/// `edit` is null or 48 readable bytes.
unsafe fn edit_trigs_call<C: CoreApi, F: PatternFields, G: PatternTrigs>(
    owner: &mut Sequencer,
    core: &C,
    handle: *const u8,
    track: u32,
    edit: *const u8,
) -> i32 {
    for_module(core, handle, |consumer| {
        if edit.is_null() {
            return Err(E_FORMAT);
        }
        let bytes = core::slice::from_raw_parts(edit, EDIT_BYTES);
        let mask = |at: usize| -> [u8; MASK_BYTES] {
            bytes[at * MASK_BYTES..(at + 1) * MASK_BYTES]
                .try_into()
                .unwrap_or([0; MASK_BYTES])
        };
        let edit = TrigEdit::from_masks(mask(0), mask(1), mask(2)).map_err(|_| E_FORMAT)?;
        owner.edit_trigs::<C, F, G>(core, consumer, track, &edit)
    })
}

/// `dk_sequencer_freeze_rests(seq, track)`: see `Sequencer::freeze_rests`.
fn freeze_rests_call<C: CoreApi, F: PatternFields, G: PatternTrigs, X: Transport>(
    owner: &mut Sequencer,
    core: &C,
    handle: *const u8,
    track: u32,
) -> i32 {
    for_module(core, handle, |consumer| {
        owner.freeze_rests::<C, F, G, X>(core, consumer, track)
    })
}

/// # Safety
/// `seq` is a handle `dk_sequencer_open` gave out, or any value (the call checks it); `out` is null or 32 writable bytes.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_trigs(seq: *mut u8, track: u32, out: *mut u8) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| trigs_call::<FirmwarePattern, FirmwareTrigs>(s, seq, track, out))
        .unwrap_or(E_BUSY)
}

/// # Safety
/// `seq` is a handle `dk_sequencer_open` gave out, or any value (the call checks it); `edit` is null or 48 readable bytes.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_edit_trigs(seq: *mut u8, track: u32, edit: *const u8) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| {
            edit_trigs_call::<_, FirmwarePattern, FirmwareTrigs>(s, &ImportCore, seq, track, edit)
        })
        .unwrap_or(E_BUSY)
}

/// # Safety
/// `seq` is a handle `dk_sequencer_open` gave out, or any value (the call checks it).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_sequencer_freeze_rests(seq: *mut u8, track: u32) -> i32 {
    crate::DK_SVC_OWNER
        .with(|s| {
            freeze_rests_call::<_, FirmwarePattern, FirmwareTrigs, FirmwareTransport>(
                s,
                &ImportCore,
                seq,
                track,
            )
        })
        .unwrap_or(E_BUSY)
}

// the entries have the types sdk/sdk.toml gives the imports
const _: api::DkSequencerTrigsFn = dk_sequencer_trigs;
const _: api::DkSequencerEditTrigsFn = dk_sequencer_edit_trigs;
const _: api::DkSequencerFreezeRestsFn = dk_sequencer_freeze_rests;

#[cfg(all(test, not(feature = "as-service-file")))]
mod tests;
