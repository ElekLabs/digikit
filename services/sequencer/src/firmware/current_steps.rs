//! `CurrentSteps`: where the firmware's per-track current step is read (`cf.sequencer.value.current_step`, a byte for each track).
//!
//! The crate is neutral: it names no address. The service file implements the trait over the port's value (`dks/src/firmware/steps.rs`) and the crate's tests over an array. A plain read of one byte.
use dkrt_abi::provider::Status;

pub trait CurrentSteps {
    /// The step counter of `track` as the firmware keeps it: with a step list it runs past the list's count (finding 196 section 5). `E_NOT_FOUND` when the port has no such value; never a made-up 0.
    fn step(track: u32) -> Result<u32, Status>;
}

/// Counters a test sets per thread: no firmware, no shared state between tests.
#[cfg(test)]
pub(crate) mod fake {
    use super::CurrentSteps;
    use core::cell::Cell;
    use dkrt_abi::provider::Status;
    use dkrt_sdk::E_NOT_FOUND;

    std::thread_local! {
        static STEPS: Cell<[u32; 16]> = const { Cell::new([0; 16]) };
        static ABSENT: Cell<bool> = const { Cell::new(false) };
    }

    pub(crate) struct FakeSteps;

    impl FakeSteps {
        pub(crate) fn set(track: u32, step: u32) {
            STEPS.with(|s| {
                let mut all = s.get();
                all[track as usize] = step;
                s.set(all);
            });
        }
    }

    impl FakeSteps {
        /// A port without the value.
        pub(crate) fn absent(absent: bool) {
            ABSENT.with(|a| a.set(absent));
        }
    }

    impl CurrentSteps for FakeSteps {
        fn step(track: u32) -> Result<u32, Status> {
            if ABSENT.with(Cell::get) {
                return Err(E_NOT_FOUND);
            }
            Ok(STEPS.with(|s| s.get().get(track as usize).copied().unwrap_or(0)))
        }
    }
}
