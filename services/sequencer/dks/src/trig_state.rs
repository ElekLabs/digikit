//! The one `TrigState` of the file: the owner, the two hooks and the pass clock get it from here.
use crate::firmware::passes::FirmwarePasses;
use dkrt_svc_sequencer::{TrigState, TrigStateHome};

#[cfg(target_arch = "m68k")]
impl TrigStateHome for FirmwarePasses {
    fn trig_state() -> &'static TrigState {
        static TRIG_STATE: TrigState = TrigState::new();
        &TRIG_STATE
    }
}

/// On a host the file is linked into the tests: each test thread has its own, so tests run side by side.
#[cfg(not(target_arch = "m68k"))]
impl TrigStateHome for FirmwarePasses {
    fn trig_state() -> &'static TrigState {
        std::thread_local! {
            static TRIG_STATE: &'static TrigState = std::boxed::Box::leak(std::boxed::Box::default());
        }
        TRIG_STATE.with(|state| *state)
    }
}
