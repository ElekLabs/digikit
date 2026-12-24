//! The watch over the DSP: it reads the DSP's diagnostics reply, decides from its heartbeat whether the DSP runs or stopped, logs what a stop shows, and ends a
//! lasting stop in the hang record and a reset. The fault record, `dk/fault`, ABOUT and the machine table read its results. What it logs goes through `dlog::ev`.
//!
//! Owners, one concern each: `Watcher` drives and holds the effects; `Liveness` decides; `Beat` is one heartbeat value; `Reply` is the diagnostics block;
//! `Blame` gathers where the stop was; `ReplyLog` logs replies; `HealthSnapshot` logs the load every ten seconds; `Deadline` is a point on the block clock; `DiagLink` and `HangRecorder` are the two seams to the firmware.
mod beat;
mod blame;
mod deadline;
mod diag_link;
mod hang_recorder;
mod health_snapshot;
mod liveness;
mod reply;
mod reply_log;
mod watcher;

pub(crate) use watcher::{dsp_stopped, hang_may_reset, heartbeat, stop_crumb, tick};
