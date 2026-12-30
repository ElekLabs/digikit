//! The control change as the MIDI task brings it: the leaf of `hooks.s` and the function it calls.
use crate::firmware::{Fw, CALLS, MAPPINGS, SOURCES, WORD};
use crate::Owner;
use core::ffi::c_void;
use dkrt_svc_midi::stock_call::limits;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_rt::ImportCore;

#[cfg(target_arch = "m68k")]
core::arch::global_asm!(include_str!("hooks.s"));

#[cfg(target_arch = "m68k")]
extern "C" {
    fn midi_cc_leaf();
    fn midi_note_on_leaf();
    fn midi_note_off_leaf();
}
#[cfg(not(target_arch = "m68k"))]
mod host_leaves {
    pub extern "C" fn midi_cc_leaf() {}
    pub extern "C" fn midi_note_on_leaf() {}
    pub extern "C" fn midi_note_off_leaf() {}
}
#[cfg(not(target_arch = "m68k"))]
use host_leaves::*;

/// The bytes of each patch: the address of its leaf.
pub fn leaf(_: &Owner) -> u32 {
    DevAddr::of_code(midi_cc_leaf as *const ()).get()
}

pub fn note_on_leaf(_: &Owner) -> u32 {
    DevAddr::of_code(midi_note_on_leaf as *const ()).get()
}

pub fn note_off_leaf(_: &Owner) -> u32 {
    DevAddr::of_code(midi_note_off_leaf as *const ()).get()
}

/// One control change or note message in the MIDI task: not 0 when LEARN caught it or a mapping took it.
///
/// # Safety
/// `message` points at the three bytes of the message.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn midi_take(message: *const [u8; 3]) -> u32 {
    // SAFETY: the dispatch gives the message
    let message = unsafe { *message };
    let Some(control) = SOURCES.read(message) else {
        return 0;
    };
    // the control that LEARN waits for sets nothing
    if WORD.catch(&control) {
        return 1;
    }
    let Some(limits) = limits(ImportCore.device_id()) else {
        return 0;
    };
    u32::from(CALLS.run(&MAPPINGS, &control, &Fw, limits))
}

/// The words of the firmware's `KeyEvent` that the key routine reads: the key's id at +0xc and the flags at +0x10.
const KEY_CODE_WORD: usize = 3;
const KEY_FLAGS_WORD: usize = 4;

/// The routine of the service's row in `key_subscribers` (`core/input`), for every key event of the panel in the UI task, before any view: 1 when LEARN takes the
/// press of a data knob, and with it the repeats and the release of that press.
///
/// # Safety
/// The key walker calls it: `ev` points at the firmware's `KeyEvent`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_midi_key(_vc: *mut c_void, ev: *const c_void) -> u32 {
    let words = ev.cast::<u32>();
    // SAFETY: the caller's event
    let (code, flags) = unsafe {
        (
            words.add(KEY_CODE_WORD).read(),
            words.add(KEY_FLAGS_WORD).read(),
        )
    };
    // no owner, or a call of the service that is running: the event goes on
    let taken = crate::DK_SVC_OWNER.with(|s| s.learn_key(&ImportCore, code, flags));
    u32::from(taken.unwrap_or(false))
}
