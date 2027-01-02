//! The signal path of a device as a graph: its stages and parts are the boxes, audio is the lines (docs/design/device-model.md).
//!
//! A [`SignalGraph`] only answers questions about the stock path and the places where a module can sit. It holds no position and no
//! cost, and nothing of it goes onto a device: the Workbench reads what `patchkit gen` writes from it.

mod edge;
mod graph;
mod load;
mod node;

pub use edge::Edge;
pub use graph::{GraphError, SignalGraph};
pub use load::SignalLoadError;
pub(crate) use load::Table;
pub use node::{Node, Owner};
