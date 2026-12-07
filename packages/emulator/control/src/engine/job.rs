//! A stepping job: what ends it, what it is for and how long it has run.

use std::{path::PathBuf, time::Instant};

use serde_json::Value;

use super::{CheckpointJob, EngineResult, FlashBoot};

/// Most guest instructions a cold boot may take before it is called stuck.
pub(crate) const BOOT_LIMIT: u64 = 3_000_000_000;

pub(crate) enum Until {
    Elapsed(u64),
    Icount(u64),
    Frames(u64),
}

pub(crate) enum JobKind {
    Steps {
        end: u64,
    },
    Until(Until),
    /// A cold boot to the ready state; saves the snapshot cache when given.
    Boot {
        cache: Option<PathBuf>,
        limit: u64,
    },
    /// Step to a quiet point and save the running pair.
    #[cfg_attr(not(feature = "sharc"), allow(dead_code))]
    Checkpoint(CheckpointJob),
}

/// What the plumbing holds to match a finished job with the request that started it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Ticket(pub(super) u64);

pub(crate) struct Job {
    pub(crate) kind: JobKind,
    pub(crate) ticket: Ticket,
    /// A ColdFire-only guest flash publishes its receipt when the boot reaches ready.
    pub(crate) flash_boot: Option<FlashBoot>,
    pub(crate) started: Instant,
    pub(crate) wall_limit: Option<f64>,
    /// Fields merged into the final result (the `firmware.load` report).
    pub(crate) partial: Value,
    /// A scenario-style label for events.
    pub(crate) label: &'static str,
}

/// A job that ended: the plumbing answers the request of `ticket` with `result`.
pub(crate) struct JobDone {
    pub(crate) ticket: Ticket,
    pub(crate) result: EngineResult,
}
