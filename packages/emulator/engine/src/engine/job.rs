//! A stepping job: what ends it, what it is for and how long it has run.

use std::{path::PathBuf, time::Instant};

use serde_json::Value;

use super::{CheckpointJob, EngineResult, FlashBoot, InitialButtons, Sampler};

/// Most guest instructions a cold boot may take before it is called stuck.
pub const BOOT_LIMIT: u64 = 3_000_000_000;

pub enum Until {
    Elapsed(u64),
    Icount(u64),
    Frames(u64),
}

pub enum JobKind {
    Steps {
        end: u64,
    },
    Until(Until),
    /// Guest longwords read at fixed steps of emulated time (`mem.cf.sample`).
    Sample(Sampler),
    /// A cold boot to the ready state; saves the snapshot cache when given.
    Boot {
        cache: Option<PathBuf>,
        limit: u64,
        /// The keys the load holds from the first instruction: a guest reset before ready boots again with them.
        initial_buttons: InitialButtons,
    },
    /// Step to a quiet point and save the running pair.
    #[cfg_attr(not(feature = "sharc"), allow(dead_code))]
    Checkpoint(CheckpointJob),
}

/// What the plumbing holds to match a finished job with the request that started it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Ticket(pub(super) u64);

pub struct Job {
    pub kind: JobKind,
    pub ticket: Ticket,
    /// A ColdFire-only guest flash publishes its receipt when the boot reaches ready.
    pub flash_boot: Option<FlashBoot>,
    pub started: Instant,
    pub wall_limit: Option<f64>,
    /// Fields merged into the final result (the `firmware.load` report).
    pub partial: Value,
    /// A scenario-style label for events.
    pub label: &'static str,
}

/// A job that ended: the plumbing answers the request of `ticket` with `result`.
pub struct JobDone {
    pub ticket: Ticket,
    pub result: EngineResult,
}
