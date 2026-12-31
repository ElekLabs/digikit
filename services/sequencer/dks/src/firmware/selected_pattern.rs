//! `FirmwareSelectedPattern`: the selected pattern as the firmware's own pattern accessor finds it: the sequencer states and their index (`cf.pattern.fn.sequencer_states`, `selected_index`), UI task.
use dkrt_svc_rt::dkrt_abi::provider::Status;
use dkrt_svc_sequencer::SelectedPattern;

pub struct FirmwareSelectedPattern;

#[cfg(target_arch = "m68k")]
impl SelectedPattern for FirmwareSelectedPattern {
    fn index() -> Result<u32, Status> {
        extern "C" {
            fn seq_states() -> u32;
            fn seq_selected_index(states: u32) -> i32;
        }
        let absent = [seq_states as usize, seq_selected_index as usize]
            .into_iter()
            .any(|f| core::hint::black_box(f) == 0);
        if absent {
            return Err(dkrt_sdk::E_NOT_FOUND);
        }
        // SAFETY: the port file resolves the symbols to the firmware's singleton getter and the accessor of its index
        let index = unsafe { seq_selected_index(seq_states()) };
        Ok(index.clamp(0, 127) as u32)
    }
}

#[cfg(not(target_arch = "m68k"))]
impl SelectedPattern for FirmwareSelectedPattern {
    fn index() -> Result<u32, Status> {
        Err(dkrt_sdk::E_BUSY)
    }
}
