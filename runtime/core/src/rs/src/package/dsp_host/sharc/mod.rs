//! The SHARC variant: today's DSP loader of the system package, split by what it does.

mod check;
mod host;
mod link;
mod place;
mod slots;
mod state;
mod step;

pub(crate) use check::extent;
pub(crate) use host::SharcHost;
pub(crate) use link::*;
pub(crate) use state::*;
pub(crate) use step::state;
