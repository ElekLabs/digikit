//! The CF and SHARC profilers: which core a request names and the peer it needs.

use super::*;

/// The ColdFire core a `cf.profile` call addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "cf-profile"), allow(dead_code))]
enum CfCore {
    Main,
    Peer,
}

#[cfg_attr(not(feature = "cf-profile"), allow(dead_code))]
impl CfCore {
    pub(super) fn parse(core: Option<&str>) -> Result<Self, RpcError> {
        match core {
            None | Some("main") => Ok(Self::Main),
            Some("peer") => Ok(Self::Peer),
            Some(other) => Err(RpcError::bad_params(format!(
                "core is \"main\" or \"peer\", not \"{other}\""
            ))),
        }
    }
}

/// The peer profile needs a peer core in the runtime (its presence comes from the device profile).
#[cfg_attr(not(feature = "cf-profile"), allow(dead_code))]
fn require_peer(has_peer_cpu: bool) -> Result<(), RpcError> {
    if has_peer_cpu {
        Ok(())
    } else {
        Err(RpcError::bad_params(
            "no peer CPU in this runtime (the device has none, or it runs the mailbox responder)",
        ))
    }
}

impl Controller {
    /// `cf.profile {enable?, core?}`: true starts the ColdFire profile of the core and clears it, false stops and clears, no `enable`
    /// reads the counters since the start (like `sharc.profile`). `core` is `"main"` (default) or `"peer"` (the second ColdFire of a
    /// two-CPU board; refused where the runtime has none). The cores are independent.
    pub(super) fn rpc_cf_profile(&mut self, p: &Params) -> RpcResult {
        #[cfg(feature = "cf-profile")]
        {
            let enable = p.opt_bool("enable")?;
            let core = CfCore::parse(p.opt_str("core")?)?;
            if core == CfCore::Peer {
                return self.rpc_cf_profile_peer(enable);
            }
            let restarts = self.cf_profile_restarts;
            // Set before the runtime call: a stop always clears the flag, a start is kept until a runtime arms it.
            if let Some(on) = enable {
                self.cf_profile_wanted = on;
                self.cf_profile_restarts = 0;
            }
            self.with_runtime(|r| {
                if let Some(on) = enable {
                    r.set_cf_profile(on);
                    return Ok(json!({"enabled": on, "core": "main"}));
                }
                let mut v = r.cf_profile();
                v["core"] = "main".into();
                v["controller_cpu_ns"] = elektron_native_boot::thread_cpu_ns().into();
                v["restarts"] = restarts.into();
                Ok(v)
            })
        }
        #[cfg(not(feature = "cf-profile"))]
        {
            let _ = p;
            Err(RpcError::new(
                code::METHOD_NOT_FOUND,
                "built without cf-profile",
            ))
        }
    }

    /// The `core: "peer"` half of `cf.profile`.
    #[cfg(feature = "cf-profile")]
    fn rpc_cf_profile_peer(&mut self, enable: Option<bool>) -> RpcResult {
        let restarts = self.cf_profile_peer_restarts;
        let runtime = self.runtime.as_mut().ok_or_else(RpcError::no_firmware)?;
        require_peer(runtime.has_peer_cpu())?;
        if let Some(on) = enable {
            self.cf_profile_peer_wanted = on;
            self.cf_profile_peer_restarts = 0;
            runtime.set_peer_profile(on);
            return Ok(json!({"enabled": on, "core": "peer"}));
        }
        let mut v = runtime.peer_profile().ok_or_else(|| {
            RpcError::bad_params(
                "the peer profile is off: start it with cf.profile {enable: true, core: \"peer\"}",
            )
        })?;
        v["restarts"] = restarts.into();
        Ok(v)
    }

    /// `sharc.profile {enable?}`: DSP instruction counts as raw `dk.profile/1` counters (docs/CONTROL.md). `enable: true` starts (and clears) the
    /// counting, `enable: false` stops and clears it; no `enable` reads the cumulative counts. Only with the `sharc-profile` feature.
    pub(super) fn rpc_sharc_profile(&mut self, p: &Params) -> RpcResult {
        #[cfg(feature = "sharc-profile")]
        {
            let enable = p.opt_bool("enable")?;
            let started = self.sharc_profile_base;
            let restarts = self.sharc_profile_restarts;
            if let Some(on) = enable {
                self.sharc_profile_wanted = on;
                self.sharc_profile_restarts = 0;
            }
            let mut now = None;
            let answer = self.with_runtime(|r| {
                let unavailable = |m: &str| RpcError::new(code::AUDIO_UNAVAILABLE, m);
                if let Some(on) = enable {
                    if !r.set_sharc_profile(on) {
                        return Err(unavailable("no DSP audio session"));
                    }
                    let frames = r.frames_sent();
                    now = r.worker_report().map(|w| {
                        let t = w.tiers.as_ref();
                        (
                            frames,
                            t.map_or(0, |t| t.icount),
                            t.map_or(0, |t| t.idle_skipped),
                        )
                    });
                    return Ok(json!({"enabled": on}));
                }
                let w = r
                    .worker_report()
                    .ok_or_else(|| unavailable("no DSP audio session"))?;
                let (Some(regions), Some(hist)) = (w.region_profile.as_ref(), w.pc_hist.as_ref())
                else {
                    return Err(unavailable(
                        "the DSP profile is off (call sharc.profile with enable: true)",
                    ));
                };
                let counts = crate::sharc_profile::SharcCounts {
                    blocks: r.frames_sent().saturating_sub(started.0),
                    icount: w
                        .tiers
                        .as_ref()
                        .map_or(0, |t| t.icount.saturating_sub(started.1)),
                    idle_skipped: w
                        .tiers
                        .as_ref()
                        .map_or(0, |t| t.idle_skipped.saturating_sub(started.2)),
                    regions: regions
                        .entries()
                        .map(|(pc, e)| (pc, e.fast.instructions, e.aot.instructions))
                        .collect(),
                    hist: hist.clone(),
                    engine: w.tiers.as_ref().map_or_else(Default::default, |t| {
                        crate::sharc_profile::EngineTiers {
                            fast: t.fast_insns,
                            block: t.block_instructions.saturating_sub(t.fast_insns),
                            interpreted: t.interpreted,
                            idle_skipped: t.idle_skipped,
                            traps: t.traps + t.block_traps,
                        }
                    }),
                };
                let mut v = crate::sharc_profile::profile_json(&counts);
                v["restarts"] = restarts.into();
                Ok(v)
            })?;
            if let Some(base) = now {
                self.sharc_profile_base = base;
            }
            Ok(answer)
        }
        #[cfg(not(feature = "sharc-profile"))]
        {
            let _ = p;
            Err(RpcError::new(
                code::METHOD_NOT_FOUND,
                "built without sharc-profile",
            ))
        }
    }
}

#[cfg(all(test, feature = "sharc"))]
mod tests;
