//! [`Node`]: one box of the topology.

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
    pub(super) stage: Option<String>,
    pub(super) kinds: Vec<Kind>,
    pub(super) part: Option<String>,
    pub(super) site: Option<String>,
    pub(super) set_by: Option<String>,
    pub(super) analog: bool,
    pub(super) source: bool,
    pub(super) sink: bool,
    pub(super) checked: bool,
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

    /// Whether the node was read from the firmware. A node that was not is drawn as unproven.
    pub fn is_checked(&self) -> bool {
        self.checked
    }

    /// Where the fact comes from.
    pub fn evidence(&self) -> &str {
        &self.evidence
    }

    /// What would settle an unproven node.
    pub fn open(&self) -> Option<&str> {
        self.open.as_deref()
    }
}
