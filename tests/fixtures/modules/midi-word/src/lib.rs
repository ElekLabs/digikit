//! Probe fixture (finding 246): a service that replaces the CC handler word of the MIDI task's status table (`cf.midi.hook.cc_word`, 4 bytes) with a leaf that counts and jumps to
//! the stock handler. The loader writes the word at load and the stock bytes back before `stop`. Test only.
#![cfg_attr(target_arch = "m68k", no_std)]
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

use core::mem::MaybeUninit;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::provider::{Provider, Status};
/// `DK_E_BUSY` of sdk/include/dk/core/status.h.
const E_BUSY: Status = -12;

#[cfg(target_arch = "m68k")]
core::arch::global_asm!(include_str!("leaf.s"));

#[cfg(target_arch = "m68k")]
extern "C" {
    fn midi_word_leaf();
    fn midi_rw_tick(ctx: *mut u8);
    static midi_rw: [u32; 150];
}
#[cfg(not(target_arch = "m68k"))]
extern "C" fn midi_word_leaf() {}
#[cfg(not(target_arch = "m68k"))]
unsafe extern "C" fn midi_rw_tick(_: *mut u8) {}
#[cfg(not(target_arch = "m68k"))]
#[allow(non_upper_case_globals)]
static midi_rw: [u32; 150] = [0; 150];

pub struct MidiWord;

impl MidiWord {
    /// The bytes of the patch: the address of the leaf.
    fn leaf(&self) -> u32 {
        midi_word_leaf as *const () as usize as u32
    }
}

impl<C: CoreApi> Provider<C> for MidiWord {
    fn start_in(_: &C, slot: &mut MaybeUninit<MidiWord>) -> Result<(), Status> {
        slot.write(MidiWord);
        Ok(())
    }

    /// Busy while a D call of the rewrite leaf is in flight (word 140 of `midi_rw`), so no take-down frees the leaf under the MIDI task.
    /// Word 141 not 0 is the probe's negative control: the count is ignored. Word 147 not 0 keeps a take-down waiting until the test is ready.
    fn can_stop(&self, _: &C) -> Result<(), Status> {
        // SAFETY: two words of the file's own static, written by the leaf and the test; a volatile read takes what is there now.
        let (in_flight, ignore, stall) = unsafe {
            (
                core::ptr::addr_of!(midi_rw).cast::<u32>().add(140).read_volatile(),
                core::ptr::addr_of!(midi_rw).cast::<u32>().add(141).read_volatile(),
                core::ptr::addr_of!(midi_rw).cast::<u32>().add(147).read_volatile(),
            )
        };
        if stall != 0 || (in_flight != 0 && ignore == 0) {
            Err(E_BUSY)
        } else {
            Ok(())
        }
    }
}

#[no_mangle]
pub extern "C" fn midi_word_value() -> u32 {
    1
}

dkrt_svc_rt::service!(
    MidiWord,
    "midi-word",
    &[],
    parts = [],
    hooks = [],
    fills = [],
    patches = [("cf.midi.hook.cc_word", 4, MidiWord::leaf)],
    exports = [("midi_word_value", midi_word_value)],
    tick = midi_rw_tick
);
