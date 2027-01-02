//! One fill on the worker task: `job` hands it between the tasks, `sender` sends its pages.
mod job;
mod sender;

pub use job::{FillJob, Order};
pub use sender::Failed;
