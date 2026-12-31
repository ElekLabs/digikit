//! The play cases of a test plan: play a module on the rig and check what comes out.

mod before_note;
mod check;
mod effect;
mod input;
mod judged;
mod machine;
mod recorded;
mod run;
mod trace;

pub(crate) use check::evaluate_signal_check;
pub(crate) use recorded::Recorded;
pub(crate) use run::run;
use trace::Trace;

pub(crate) const FS: f64 = 48_000.0;
