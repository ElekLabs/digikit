//! The CF and SHARC profilers a client switched on: a new runtime starts them again, and the reader can tell its recording has a gap.

use super::*;

/// `cf.profile` and `sharc.profile` were switched on and not off since (`*_wanted`): a new runtime (firmware load, restart) starts them
/// again. `*_restarts` counts how many times a new runtime re-armed each profile since the last explicit `enable` of that profile: the
/// counters of a read restarted that many times.
pub(super) struct Profiling {
    /// DSP blocks, instructions, idle-skipped instructions and host cost the worker had counted when `sharc.profile` started counting.
    sharc_base: crate::sharc_profile::SharcBase,
    #[cfg(feature = "cf-profile")]
    cf_wanted: bool,
    #[cfg(feature = "cf-profile")]
    peer_wanted: bool,
    #[cfg(feature = "sharc-profile")]
    sharc_wanted: bool,
    #[cfg(feature = "cf-profile")]
    cf_restarts: u64,
    #[cfg(feature = "cf-profile")]
    peer_restarts: u64,
    #[cfg(feature = "sharc-profile")]
    sharc_restarts: u64,
}

impl Profiling {
    pub(super) fn new() -> Self {
        Self {
            sharc_base: Default::default(),
            #[cfg(feature = "cf-profile")]
            cf_wanted: false,
            #[cfg(feature = "cf-profile")]
            peer_wanted: false,
            #[cfg(feature = "sharc-profile")]
            sharc_wanted: false,
            #[cfg(feature = "cf-profile")]
            cf_restarts: 0,
            #[cfg(feature = "cf-profile")]
            peer_restarts: 0,
            #[cfg(feature = "sharc-profile")]
            sharc_restarts: 0,
        }
    }

    #[cfg(feature = "sharc-profile")]
    pub(super) fn sharc_base(&self) -> crate::sharc_profile::SharcBase {
        self.sharc_base
    }

    pub(super) fn set_sharc_base(&mut self, base: crate::sharc_profile::SharcBase) {
        self.sharc_base = base;
    }

    #[cfg(feature = "cf-profile")]
    pub(super) fn cf_restarts(&self) -> u64 {
        self.cf_restarts
    }

    #[cfg(feature = "cf-profile")]
    pub(super) fn cf_wanted(&self) -> bool {
        self.cf_wanted
    }

    /// `cf.profile {enable}` of the main core: remembered for the runtimes that follow; the restart count starts again.
    #[cfg(feature = "cf-profile")]
    pub(super) fn want_cf(&mut self, on: bool) {
        self.cf_wanted = on;
        self.cf_restarts = 0;
    }

    #[cfg(feature = "cf-profile")]
    pub(super) fn cf_rearmed(&mut self) {
        self.cf_restarts += 1;
    }

    #[cfg(feature = "cf-profile")]
    pub(super) fn peer_restarts(&self) -> u64 {
        self.peer_restarts
    }

    #[cfg(feature = "cf-profile")]
    pub(super) fn peer_wanted(&self) -> bool {
        self.peer_wanted
    }

    #[cfg(feature = "cf-profile")]
    pub(super) fn want_peer(&mut self, on: bool) {
        self.peer_wanted = on;
        self.peer_restarts = 0;
    }

    #[cfg(feature = "cf-profile")]
    pub(super) fn peer_rearmed(&mut self) {
        self.peer_restarts += 1;
    }

    #[cfg(feature = "sharc-profile")]
    pub(super) fn sharc_restarts(&self) -> u64 {
        self.sharc_restarts
    }

    #[cfg(feature = "sharc-profile")]
    pub(super) fn sharc_wanted(&self) -> bool {
        self.sharc_wanted
    }

    #[cfg(feature = "sharc-profile")]
    pub(super) fn want_sharc(&mut self, on: bool) {
        self.sharc_wanted = on;
        self.sharc_restarts = 0;
    }

    #[cfg(feature = "sharc-profile")]
    pub(super) fn sharc_rearmed(&mut self) {
        self.sharc_restarts += 1;
    }
}

/// Arms each runtime the engine installs with the profilers a client switched on.
pub(super) struct ProfileArming(pub(super) Arc<Mutex<Profiling>>);

impl engine::RuntimeArming for ProfileArming {
    #[cfg_attr(
        not(any(feature = "cf-profile", feature = "sharc-profile")),
        allow(unused_variables)
    )]
    fn arm(&self, runtime: &mut Runtime) {
        let mut profiling = self.0.lock().expect("profiling");
        profiling.set_sharc_base(Default::default());
        #[cfg(feature = "cf-profile")]
        if profiling.cf_wanted() {
            runtime.set_cf_profile(true);
            profiling.cf_rearmed();
        }
        #[cfg(feature = "cf-profile")]
        if profiling.peer_wanted() && runtime.set_peer_profile(true) {
            profiling.peer_rearmed();
        }
        // A runtime without a DSP session answers false: it does not count and does not fail the install.
        #[cfg(feature = "sharc-profile")]
        if profiling.sharc_wanted() && runtime.set_sharc_profile(true) {
            profiling.sharc_rearmed();
        }
    }
}
