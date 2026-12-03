//! A stepping job: what ends it, what it is for and how long it has run.

use super::*;

pub(super) enum Until {
    Elapsed(u64),
    Icount(u64),
    Frames(u64),
}

pub(super) enum JobKind {
    Steps {
        end: u64,
    },
    Until(Until),
    /// A cold boot to the ready state; saves the snapshot cache when given.
    Boot {
        cache: Option<PathBuf>,
        limit: u64,
    },
    /// Step to a quiet point and save the running pair (`checkpoint.rs`).
    Checkpoint(checkpoint::CheckpointJob),
}

pub(super) struct Job {
    pub(super) kind: JobKind,
    /// A ColdFire-only guest flash publishes its receipt when the boot reaches ready.
    pub(super) flash_boot: Option<FlashBoot>,
    pub(super) reply: RpcReply,
    pub(super) started: Instant,
    pub(super) wall_limit: Option<f64>,
    /// Fields merged into the final result (the `firmware.load` report).
    pub(super) partial: Value,
    /// A scenario-style label for events.
    pub(super) label: &'static str,
}
