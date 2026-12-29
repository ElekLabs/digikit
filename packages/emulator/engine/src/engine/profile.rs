//! The ColdFire and SHARC profilers' readings: what the runtime counted. Whether a client switched a profiler on, and the restarts
//! a new runtime caused, are the plumbing's (`Profiling`).

use super::*;
#[cfg(feature = "cf-profile")]
use elektron_native_boot::cfprof::Sampling;

impl Engine {
    /// Start (and clear) or stop (and clear) the main core's ColdFire profile.
    #[cfg(feature = "cf-profile")]
    pub fn set_cf_profile(&mut self, sampling: Option<Sampling>) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.set_cf_profile(sampling);
            Ok(())
        })
    }

    /// The main core's counters since the start.
    #[cfg(feature = "cf-profile")]
    pub fn cf_profile(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| Ok(r.cf_profile()))
    }

    /// Whether the runtime has a peer core (its presence comes from the device profile).
    #[cfg(feature = "cf-profile")]
    pub fn has_peer_cpu(&mut self) -> EngineResult<bool> {
        self.with_runtime(|r| Ok(r.has_peer_cpu()))
    }

    /// Start (and clear) or stop the peer core's ColdFire profile.
    #[cfg(feature = "cf-profile")]
    pub fn set_peer_profile(&mut self, sampling: Option<Sampling>) -> EngineResult<()> {
        self.with_runtime(|r| {
            r.set_peer_profile(sampling);
            Ok(())
        })
    }

    /// The peer core's counters, or why there are none.
    #[cfg(feature = "cf-profile")]
    pub fn peer_profile(&mut self) -> EngineResult<Value> {
        self.with_runtime(|r| {
            r.peer_profile().ok_or_else(|| {
                EngineError::bad_params(
                    "the peer profile is off: start it with cf.profile {enable: true, core: \"peer\"}",
                )
            })
        })
    }

    /// The SHARC fast tier's report per root; `None` is a DSP without a fast tier. `cov` sets the decline and exit counting
    /// first, `reset` clears those counters after the read.
    #[cfg(feature = "sharc")]
    pub fn sharc_tier_report(
        &mut self,
        cov: Option<bool>,
        reset: bool,
    ) -> EngineResult<Option<sharc_peer::TierReport>> {
        self.with_runtime(|r| {
            r.sharc_tier_report(cov, reset).ok_or_else(|| {
                EngineError::new(ErrorKind::AudioUnavailable, "no DSP audio session")
            })
        })
    }

    /// Switch the DSP profile on or off. On: the DSP blocks, instructions and idle-skipped instructions the worker had counted
    /// (the base later readings subtract).
    #[cfg(feature = "sharc-profile")]
    pub fn set_sharc_profile(
        &mut self,
        on: bool,
    ) -> EngineResult<Option<crate::sharc_profile::SharcBase>> {
        self.with_runtime(|r| {
            if !r.set_sharc_profile(on) {
                return Err(EngineError::new(
                    ErrorKind::AudioUnavailable,
                    "no DSP audio session",
                ));
            }
            let frames = r.frames_sent();
            Ok(r.worker_report().map(|w| {
                let t = w.tiers.as_ref();
                crate::sharc_profile::SharcBase {
                    blocks: frames,
                    icount: t.map_or(0, |t| t.icount),
                    idle_skipped: t.map_or(0, |t| t.idle_skipped),
                    host: host_cost(&w),
                }
            }))
        })
    }

    /// The DSP profile's counts since `started` (the base `set_sharc_profile` answered).
    #[cfg(feature = "sharc-profile")]
    pub fn sharc_profile(
        &mut self,
        started: crate::sharc_profile::SharcBase,
    ) -> EngineResult<crate::sharc_profile::SharcCounts> {
        self.with_runtime(|r| {
            let unavailable = |m: &str| EngineError::new(ErrorKind::AudioUnavailable, m);
            let w = r
                .worker_report()
                .ok_or_else(|| unavailable("no DSP audio session"))?;
            let (Some(regions), Some(hist)) = (w.region_profile.as_ref(), w.pc_hist.as_ref())
            else {
                return Err(unavailable(
                    "the DSP profile is off (call sharc.profile with enable: true)",
                ));
            };
            Ok(crate::sharc_profile::SharcCounts {
                blocks: r.frames_sent().saturating_sub(started.blocks),
                icount: w
                    .tiers
                    .as_ref()
                    .map_or(0, |t| t.icount.saturating_sub(started.icount)),
                idle_skipped: w
                    .tiers
                    .as_ref()
                    .map_or(0, |t| t.idle_skipped.saturating_sub(started.idle_skipped)),
                regions: regions
                    .entries()
                    .map(|(pc, e)| (pc, e.fast.instructions, e.aot.instructions))
                    .collect(),
                hist: hist.clone(),
                host: host_cost(&w).since(started.host),
                engine: w.tiers.as_ref().map_or_else(Default::default, |t| {
                    crate::sharc_profile::EngineTiers {
                        fast: t.fast_insns,
                        block: t.block_instructions.saturating_sub(t.fast_insns),
                        interpreted: t.interpreted,
                        idle_skipped: t.idle_skipped,
                        traps: t.traps + t.block_traps,
                    }
                }),
            })
        })
    }
}

/// The worker thread's host cost as the report has it.
#[cfg(feature = "sharc-profile")]
fn host_cost(w: &sharc_peer::WorkerReport) -> crate::sharc_profile::HostCost {
    crate::sharc_profile::HostCost {
        // the worker reports 0 for a counter the host lacks; a running thread never reads 0 from one it has
        cpu_ns: (w.cpu_ns != 0).then_some(w.cpu_ns),
        cycles: (w.cycles != 0).then_some(w.cycles),
        insns: (w.insns != 0).then_some(w.insns),
    }
}
