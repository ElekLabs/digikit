//! [`Node`]: one box of the topology.

use super::{NodeKind, Proof};
use crate::track::Kind;

/// Whose a node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// The firmware's own step.
    Stock,
    /// A place where a module can sit. What sits there now is not a fact of the device.
    ModulePlace,
}

/// A step of the sound: a part of a track, a stage that all tracks share, a source or an output.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Node {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) kind: NodeKind,
    pub(super) stage: Option<String>,
    pub(super) kinds: Vec<Kind>,
    pub(super) part: Option<String>,
    pub(super) site: Option<String>,
    pub(super) set_by: Option<String>,
    pub(super) analog: bool,
    pub(super) source: bool,
    pub(super) sink: bool,
    pub(super) function: Option<String>,
    pub(super) or_after: Option<String>,
    pub(super) proof: Proof,
    pub(super) evidence: String,
    pub(super) open: Option<String>,
}

impl Node {
    /// The stable id, such as `track.filter` or `send.delay`.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// What the step does.
    pub fn kind(&self) -> NodeKind {
        self.kind
    }

    /// The chain stage that runs it; `None` for an analog circuit, which no processor runs.
    pub fn stage(&self) -> Option<&str> {
        self.stage.as_deref()
    }

    /// The kinds of track that each have this node of their own; empty for a node that all tracks share.
    pub fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    pub fn is_shared(&self) -> bool {
        self.kinds.is_empty()
    }

    /// Whether a track of the kind `kind` can have this node: its own, or one that all tracks share.
    pub fn serves(&self, kind: Kind) -> bool {
        self.is_shared() || self.kinds.contains(&kind)
    }

    /// The part of a track (`[[part]]` of the device file) whose knobs set this node.
    pub fn part(&self) -> Option<&str> {
        self.part.as_deref()
    }

    /// The site of the chain where a module can sit.
    pub fn site(&self) -> Option<&str> {
        self.site.as_deref()
    }

    pub fn owner(&self) -> Owner {
        match self.site {
            Some(_) => Owner::ModulePlace,
            None => Owner::Stock,
        }
    }

    /// The knob that moves this node in the path. The topology has it at its place at the knob's default.
    pub fn set_by(&self) -> Option<&str> {
        self.set_by.as_deref()
    }

    /// The anchor (a name of `ports/fw`) of the function that does this step. Other steps can call it too: whose cost its count is,
    /// the cost groups of the chain file say.
    pub fn function(&self) -> Option<&str> {
        self.function.as_deref()
    }

    /// The node after which this step can run instead, by its routing knob.
    pub fn or_after(&self) -> Option<&str> {
        self.or_after.as_deref()
    }

    /// An analog circuit: digikit never writes it.
    pub fn is_analog(&self) -> bool {
        self.analog
    }

    pub fn is_source(&self) -> bool {
        self.source
    }

    pub fn is_sink(&self) -> bool {
        self.sink
    }

    /// What the node rests on.
    pub fn proof(&self) -> Proof {
        self.proof
    }

    /// Where the fact comes from.
    pub fn evidence(&self) -> &str {
        &self.evidence
    }

    /// What would settle in the firmware a node that was not read from it.
    pub fn open(&self) -> Option<&str> {
        self.open.as_deref()
    }
}
