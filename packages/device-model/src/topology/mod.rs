//! The topology of a device, what is connected with what: its stages and parts are the boxes, audio is the lines (docs/design/device-model.md).
//!
//! A [`Topology`] only answers questions about the stock path and the places where a module can sit. It holds no position and no
//! cost, and nothing of it goes onto a device: the Workbench reads what `patchkit gen` writes from it.

mod edge;
mod load;
mod node;
mod node_kind;
mod proof;
#[allow(clippy::module_inception)]
mod topology;

pub use edge::Edge;
pub(crate) use load::Table;
pub use load::TopologyLoadError;
pub use node::{Node, Owner};
pub use node_kind::NodeKind;
pub use proof::Proof;
pub use topology::{Topology, TopologyError};
