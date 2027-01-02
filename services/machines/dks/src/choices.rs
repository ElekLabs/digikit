//! The calls of the frame builder's interrupt: the copy of the choices (`hooks-choices.s`) and the machine type of a track's sound on the device whose sounds hold it
//! (`hooks-dt2.s`). The rules are `dkrt_svc_machines::choices`.
use dkrt_svc_machines::choices::{ChoiceWords, TrackType};

/// `ChoiceWords::copy` for the device's table.
///
/// # Safety
/// As `ChoiceWords::copy`: the hook passes the firmware's own arrays.
#[no_mangle]
pub unsafe extern "C" fn dks_copy_choices(
    input: *const u16,
    output: *mut u16,
    state: *mut u32,
    types: *const u8,
) {
    ChoiceWords::bound().copy(input, output, state, types);
}

/// The machine type of `track`'s sound behind the kit pointer at `kit`, 0 without a sound.
///
/// # Safety
/// `kit` is the frame builder's kit pointer (`cf.machine.value.frame_kit`).
#[no_mangle]
pub unsafe extern "C" fn dks_kit_type(kit: *const u8, track: u32) -> u32 {
    TrackType::KitSound
        .of(track, core::ptr::null(), kit)
        .map_or(0, u32::from)
}
