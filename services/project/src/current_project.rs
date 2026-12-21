//! The project that is current: its slot, the live image with its bookkeeping, the file it came from. UI task only (the project scope's `get`, `put` and `remove` run there too).
//!
//! Layout: `slot`, `source_file`, `applied`, `bound_view`, `binding` (the small types), `module_set` (the module list of the image), `project` (`CurrentProject` and its accessors) with its behaviour in `project/` (`scope`,
//! `install`, `bind`, `freeze`).
mod applied;
mod binding;
mod bound_view;
mod module_set;
mod project;
mod slot;
mod source_file;
mod write_live;

pub use applied::*;
use binding::*;
pub use bound_view::*;
pub use module_set::*;
pub use project::*;
pub use slot::*;
pub use source_file::*;
pub use write_live::*;
