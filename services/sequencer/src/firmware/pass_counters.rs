//! `PassCounters`: where the firmware's per-track pass counter is read (`cf.sequencer.value.pass_counter`).
//!
//! The crate is neutral: it names no address. The service file implements the trait over the port's value (`dks/src/firmware/passes.rs`) and the crate's tests over an array, so the clock and the
//! pipeline are host-tested with no firmware. A counter is a plain read of one word, safe in the interrupt and in a task.
pub trait PassCounters {
    /// The pass number of `track`: the firmware bumps it when the track wraps (finding 194). 0 for a track outside the table. A port without the value fails the build.
    fn pass(track: u32) -> u32;
}

/// Counters a test sets per thread: no firmware, no shared state between tests.
#[cfg(test)]
pub(crate) mod fake {
    use super::PassCounters;
    use core::cell::Cell;

    std::thread_local! {
        static PASSES: Cell<[u32; 16]> = const { Cell::new([0; 16]) };
    }

    pub(crate) struct FakePasses;

    impl FakePasses {
        pub(crate) fn set(track: u32, pass: u32) {
            PASSES.with(|p| {
                let mut all = p.get();
                all[track as usize] = pass;
                p.set(all);
            });
        }
    }

    impl PassCounters for FakePasses {
        fn pass(track: u32) -> u32 {
            PASSES.with(|p| p.get().get(track as usize).copied().unwrap_or(0))
        }
    }
}
