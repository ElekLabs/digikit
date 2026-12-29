//! Probe fixture (finding 246): a service that replaces the CC handler word of the MIDI task's status table (`cf.midi.hook.cc_word`, 4 bytes) with a leaf that counts and jumps to
//! the stock handler. The loader writes the word at load and the stock bytes back before `stop`. Test only.
#![cfg_attr(target_arch = "m68k", no_std)]
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

use core::mem::MaybeUninit;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::provider::{Provider, Status};

#[cfg(target_arch = "m68k")]
core::arch::global_asm!(include_str!("leaf.s"));

#[cfg(target_arch = "m68k")]
extern "C" {
    fn midi_word_leaf();
}
#[cfg(not(target_arch = "m68k"))]
extern "C" fn midi_word_leaf() {}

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
    exports = [("midi_word_value", midi_word_value)]
);
