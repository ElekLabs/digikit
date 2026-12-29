//! The CF and SHARC profilers: which core a request names and the peer it needs.

#[cfg(feature = "cf-profile")]
use super::profiling::Wanted;
use super::*;
#[cfg(feature = "cf-profile")]
use elektron_native_boot::cfprof::{MAX_INTERVAL, Sampling};

/// The `interval` and `timing` of a `cf.profile` start, over the core's default.
#[cfg(feature = "cf-profile")]
fn sampling(
    default: Sampling,
    interval: Option<u64>,
    timing: Option<bool>,
) -> Result<Sampling, RpcError> {
    let interval = match interval {
        None => default.interval,
        Some(n) => u32::try_from(n)
            .ok()
            .filter(|n| (1..=MAX_INTERVAL).contains(n))
            .ok_or_else(|| {
                RpcError::bad_params(format!(
                    "interval is 1 to {MAX_INTERVAL} instructions, not {n}"
                ))
            })?,
    };
    Ok(Sampling {
        interval,
        timing: timing.unwrap_or(default.timing),
    })
}

/// What a `cf.profile {enable: true}` call asks for, over the core's default.
#[cfg(feature = "cf-profile")]
fn wanted(default: Sampling, p: &Params) -> Result<Wanted, RpcError> {
    Ok(Wanted {
        sampling: sampling(default, p.opt_u64("interval")?, p.opt_bool("timing")?)?,
        owner: p.opt_str("owner")?.map(str::to_owned),
    })
}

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
    #[cfg_attr(
        not(any(feature = "cf-profile", feature = "sharc-profile")),
        allow(dead_code)
    )]
    fn profiling(&self) -> std::sync::MutexGuard<'_, Profiling> {
        self.profiling.lock().expect("profiling")
    }

    /// `cf.profile {enable?, core?, interval?, timing?, owner?}`: true starts the ColdFire profile of the core and clears it, false stops and
    /// clears, no `enable` reads the counters since the start (like `sharc.profile`). `interval` is the instructions per PC sample
    /// (64 on the main core, 1 on the peer), `timing: false` leaves out the path times and `run_fast` exit counts, and
    /// `owner` is a label that the read answers back. `core` is `"main"` (default) or `"peer"` (the second ColdFire of a
    /// two-CPU board; refused where the runtime has none). The cores are independent.
    pub(super) fn rpc_cf_profile(&mut self, p: &Params) -> RpcResult {
        #[cfg(feature = "cf-profile")]
        {
            let enable = p.opt_bool("enable")?;
            let core = CfCore::parse(p.opt_str("core")?)?;
            if core == CfCore::Peer {
                return self.rpc_cf_profile_peer(p, enable);
            }
            let restarts = self.profiling().cf_restarts();
            if let Some(on) = enable {
                let wanted = if on {
                    Some(wanted(Sampling::main(), p)?)
                } else {
                    None
                };
                let sampling = wanted.as_ref().map(|w| w.sampling);
                // Set before the runtime call: a stop always clears it, a start is kept until a runtime arms it.
                self.profiling().want_cf(wanted);
                self.engine.set_cf_profile(sampling)?;
                return Ok(json!({"enabled": on, "core": "main"}));
            }
            let mut v = self.engine.cf_profile()?;
            v["core"] = "main".into();
            {
                let profiling = self.profiling();
                v["enabled"] = profiling.cf_wanted().is_some().into();
                v["owner"] = json!(profiling.cf_wanted().and_then(|w| w.owner.as_deref()));
            }
            v["controller_cpu_ns"] = elektron_native_boot::thread_cpu_ns().into();
            v["restarts"] = restarts.into();
            Ok(v)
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
    fn rpc_cf_profile_peer(&mut self, p: &Params, enable: Option<bool>) -> RpcResult {
        let restarts = self.profiling().peer_restarts();
        require_peer(self.engine.has_peer_cpu()?)?;
        if let Some(on) = enable {
            let wanted = if on {
                Some(wanted(Sampling::peer(), p)?)
            } else {
                None
            };
            let sampling = wanted.as_ref().map(|w| w.sampling);
            self.profiling().want_peer(wanted);
            self.engine.set_peer_profile(sampling)?;
            return Ok(json!({"enabled": on, "core": "peer"}));
        }
        let mut v = self.engine.peer_profile()?;
        {
            let profiling = self.profiling();
            v["enabled"] = profiling.peer_wanted().is_some().into();
            v["owner"] = json!(profiling.peer_wanted().and_then(|w| w.owner.as_deref()));
        }
        v["restarts"] = restarts.into();
        Ok(v)
    }

    /// `sharc.tier_report {cov?, reset?}`: what the SHARC fast tier did per root, as plain data (docs/CONTROL.md; the profile adapter is
    /// `tierAnnotations` in packages/sharc-rig-kit). `cov: true|false` sets the decline and exit counting first (a daemon started with
    /// `SHARC_FAST_COV` has it on); `reset: true` clears those counters after the read, so the next read is the window since this
    /// one (`calls` and `insns` stay cumulative). Without a fast tier the answer is `{fast: false, roots: []}`.
    pub(super) fn rpc_sharc_tier_report(&mut self, p: &Params) -> RpcResult {
        #[cfg(feature = "sharc")]
        {
            let cov = p.opt_bool("cov")?;
            let reset = p.opt_bool("reset")?.unwrap_or(false);
            let report = self.engine.sharc_tier_report(cov, reset)?;
            Ok(crate::sharc_tier_report::tier_report_json(report.as_ref()))
        }
        #[cfg(not(feature = "sharc"))]
        {
            let _ = p;
            Err(RpcError::new(code::METHOD_NOT_FOUND, "built without sharc"))
        }
    }

    /// `sharc.profile {enable?}`: DSP instruction counts as raw `dk.profile/1` counters (docs/CONTROL.md). `enable: true` starts (and clears) the
    /// counting, `enable: false` stops and clears it; no `enable` reads the cumulative counts. Only with the `sharc-profile` feature.
    pub(super) fn rpc_sharc_profile(&mut self, p: &Params) -> RpcResult {
        #[cfg(feature = "sharc-profile")]
        {
            let enable = p.opt_bool("enable")?;
            let started = self.profiling().sharc_base();
            let restarts = self.profiling().sharc_restarts();
            if let Some(on) = enable {
                self.profiling().want_sharc(on);
            }
            if let Some(on) = enable {
                if let Some(base) = self.engine.set_sharc_profile(on)? {
                    self.profiling().set_sharc_base(base);
                }
                return Ok(json!({"enabled": on}));
            }
            let counts = self.engine.sharc_profile(started)?;
            let mut v = crate::sharc_profile::profile_json(&counts);
            v["restarts"] = restarts.into();
            Ok(v)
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
