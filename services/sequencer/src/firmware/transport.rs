//! `Transport`: whether the firmware's transport is stopped, the one fact the trig-key LEDs need besides the pass counter (finding 205).
//!
//! The crate is neutral: the service file implements the trait over the port's function (`cf.project.fn.transport_state`, `dks/src/firmware/transport.rs`) and the crate's tests over a flag. A stopped
//! transport shows the keys of the first pass the next start plays; a paused one (the counter stands where it was) keeps showing the pass that is paused.
pub trait Transport {
    /// The transport is stopped: neither playing nor paused. The firmware's two play words are 0, so the next PLAY starts the pass counters over.
    fn stopped() -> bool;
}

/// A transport a test sets per thread: no firmware, no shared state between tests.
#[cfg(test)]
pub(crate) mod fake {
    use super::Transport;
    use core::cell::Cell;

    std::thread_local! {
        static STOPPED: Cell<bool> = const { Cell::new(false) };
    }

    pub(crate) struct FakeTransport;

    impl FakeTransport {
        pub(crate) fn set(stopped: bool) {
            STOPPED.with(|s| s.set(stopped));
        }
    }

    impl Transport for FakeTransport {
        fn stopped() -> bool {
            STOPPED.with(Cell::get)
        }
    }
}
