//! What the fast tier did per root, as plain data.
//!
//! The engine keeps the counters behind its coverage switch (`SHARC_FAST_COV`, or [`FastEngine::set_cov`]); this
//! module turns them into a [`TierReport`] that any consumer (the `cov run` log lines, a profile adapter) reads.
//! Nothing here knows a profile format.

use super::{FastEngine, glue::Decline};

/// Names of [`Decline`] by its discriminant (the index of `SlotCov::declined`).
pub const DECLINE_KINDS: [&str; 5] = ["shape", "req", "window", "budget", "exit0"];

const _: () = assert!(Decline::Exit0 as usize + 1 == DECLINE_KINDS.len());

/// Where a root stands: a region was built, its build was refused, or nothing was tried yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RootState {
    Built,
    /// The reason the region was refused.
    Refused(String),
    Untried,
}

/// A place the native kernel left a root's region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TierExit {
    pub pc: u32,
    /// `stop`, `guard`, `exit`, a `g@...` guard name, or a mnemonic of the instruction that left.
    pub kind: &'static str,
    pub count: u64,
    /// Instructions the kernel retired before these exits.
    pub insns: u64,
    /// Instructions until the next fast-tier call after these exits (capped per exit).
    pub gap_insns: u64,
}

/// Calls of a root that were handed back to the interpreter, by kind (`DECLINE_KINDS`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TierDecline {
    pub kind: &'static str,
    pub count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootReport {
    pub pc: u32,
    pub state: RootState,
    pub calls: u64,
    pub insns: u64,
    /// Kinds with a nonzero count.
    pub declined: Vec<TierDecline>,
    /// Entry requirement failures by class, with counts (`decl_why`).
    pub decline_reasons: Vec<(String, u64)>,
    /// By (pc, kind), in that order.
    pub exits: Vec<TierExit>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TierReport {
    /// Whether the decline and exit counters are being kept (the coverage switch); without it they stay empty.
    pub cov: bool,
    /// One entry per root the engine knows, in root order.
    pub roots: Vec<RootReport>,
}

/// The `cov run` log line of a root, from its report.
pub fn cov_run_line(r: &RootReport) -> String {
    let exits: Vec<String> = r
        .exits
        .iter()
        .map(|e| {
            format!(
                "{:#x}:{}:{}:{}:{}",
                e.pc, e.kind, e.count, e.insns, e.gap_insns
            )
        })
        .collect();
    let why: Vec<String> = r
        .decline_reasons
        .iter()
        .map(|(w, n)| format!("{n}x {w}"))
        .collect();
    let mut declined = [0u64; DECLINE_KINDS.len()];
    for d in &r.declined {
        if let Some(i) = DECLINE_KINDS.iter().position(|k| *k == d.kind) {
            declined[i] = d.count;
        }
    }
    format!(
        "cov run root={:#x} built={} refused={} calls={} insns={} declined={declined:?} exits={} declwhy={}",
        r.pc,
        (r.state == RootState::Built) as u8,
        matches!(r.state, RootState::Refused(_)) as u8,
        r.calls,
        r.insns,
        exits.join(";"),
        why.join(";")
    )
}

impl FastEngine {
    /// The state and counters of every root. Declines, reasons and exits are counted only while the coverage
    /// switch is on ([`FastEngine::set_cov`]); `calls`, `insns` and the state are always kept.
    pub fn tier_report(&self) -> TierReport {
        let roots = self
            .pcs
            .iter()
            .zip(&self.slots)
            .map(|(pc, s)| RootReport {
                pc: *pc,
                state: match (&s.region, &s.refused) {
                    (Some(_), _) => RootState::Built,
                    (None, Some(why)) => RootState::Refused(why.clone()),
                    (None, None) => RootState::Untried,
                },
                calls: s.calls,
                insns: s.insns,
                declined: DECLINE_KINDS
                    .iter()
                    .zip(s.cov.declined)
                    .filter(|(_, n)| *n > 0)
                    .map(|(kind, count)| TierDecline { kind, count })
                    .collect(),
                decline_reasons: s
                    .cov
                    .decl_why
                    .iter()
                    .map(|(w, n)| (w.clone(), *n))
                    .collect(),
                exits: s
                    .cov
                    .exits
                    .iter()
                    .map(|((pc, kind), e)| TierExit {
                        pc: *pc,
                        kind,
                        count: e[0],
                        insns: e[1],
                        gap_insns: e[2],
                    })
                    .collect(),
            })
            .collect();
        TierReport {
            cov: self.cov,
            roots,
        }
    }

    /// Clear the decline and exit counters. `calls`, `insns` and the state are kept: the tier's own backoff and
    /// profitability decisions read them.
    pub fn reset_cov(&mut self) {
        for s in &mut self.slots {
            s.cov = Default::default();
        }
    }

    /// Keep the decline and exit counters (what `SHARC_FAST_COV` turns on at construction, plus its log lines at exit).
    pub fn set_cov(&mut self, on: bool) {
        self.cov = on;
    }
}

#[cfg(test)]
mod tests;
