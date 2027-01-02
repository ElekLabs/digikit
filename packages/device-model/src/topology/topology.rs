//! [`Topology`]: the nodes in signal order, the lines between them, and the questions the picture asks.

use super::{Edge, Node};
use crate::track::Kind;
use std::fmt;

/// Why nodes and lines are not a topology. Each one names the node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TopologyError {
    DuplicateNode(String),
    /// A line comes from a node that does not exist.
    UnknownFrom {
        to: String,
        from: String,
    },
    /// Two lines join the same two nodes.
    DuplicateLine {
        to: String,
        from: String,
    },
    /// A line joins nodes of kinds of track that never meet.
    KindsNeverMeet {
        to: String,
        from: String,
    },
    /// A node that is not a source has no way in, or a source has one.
    Inputs(String),
    /// A node that is not an output has no way out, or an output has one.
    Outputs(String),
    /// The lines form a loop through this node, and none of them is marked as a feedback.
    Cycle(String),
    /// A line marked as a feedback leads to no node that the sound passes again.
    NoLoop {
        to: String,
        from: String,
    },
    /// The node that this one can run after is not a later node.
    OrAfter(String),
    /// The sound of a track of the kind `kind` ends at this node, which is no output.
    NoWayOut {
        node: String,
        kind: Kind,
    },
}

impl fmt::Display for TopologyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use TopologyError::*;
        match self {
            DuplicateNode(id) => write!(f, "{id}: two nodes have this id"),
            UnknownFrom { to, from } => write!(f, "{to}: a line from {from}, which is no node"),
            DuplicateLine { to, from } => write!(f, "{to}: two lines from {from}"),
            KindsNeverMeet { to, from } => {
                write!(
                    f,
                    "{to}: a line from {from}, a node of other kinds of track"
                )
            }
            Inputs(id) => write!(f, "{id}: only a source has no way in, and it has none"),
            Outputs(id) => write!(f, "{id}: only an output has no way out, and it has none"),
            Cycle(id) => write!(f, "{id}: the lines form a loop through this node"),
            NoLoop { to, from } => {
                write!(
                    f,
                    "{to}: the line from {from} is marked as a feedback and closes no loop"
                )
            }
            OrAfter(id) => write!(f, "{id}: it can only run after a node that comes later"),
            NoWayOut { node, kind } => {
                write!(
                    f,
                    "{node}: a track of the kind {kind:?} gets no further to an output"
                )
            }
        }
    }
}

impl std::error::Error for TopologyError {}

/// The topology of one device. Immutable after [`Topology::build`], the one place that checks it.
#[derive(Clone, Debug, Default)]
pub struct Topology {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    read_on: String,
}

impl Topology {
    pub(crate) fn with_read_on(mut self, release: String) -> Topology {
        self.read_on = release;
        self
    }

    /// The OS release on which the facts were read; empty for a topology that no file gave.
    pub fn read_on(&self) -> &str {
        &self.read_on
    }

    /// Check the nodes and lines, and put the nodes in signal order: a node comes after all that flow into it, and else stays in the
    /// order given.
    pub fn build(nodes: Vec<Node>, edges: Vec<Edge>) -> Result<Topology, TopologyError> {
        check_lines(&nodes, &edges)?;
        let nodes = in_signal_order(nodes, &edges)?;
        let topology = Topology {
            nodes,
            edges,
            read_on: String::new(),
        };
        topology.check_feedback()?;
        topology.check_or_after()?;
        for node in &topology.nodes {
            for &kind in node.kinds() {
                if let Some(end) = topology.dead_end(node, kind) {
                    return Err(TopologyError::NoWayOut {
                        node: end.into(),
                        kind,
                    });
                }
            }
        }
        Ok(topology)
    }

    /// A feedback goes from a node to one that the sound passed on its way there.
    fn check_feedback(&self) -> Result<(), TopologyError> {
        for back in self.edges.iter().filter(|e| e.is_feedback()) {
            let mut passed = vec![back.to()];
            for node in &self.nodes {
                if self
                    .forward()
                    .any(|e| e.to() == node.id() && passed.contains(&e.from()))
                {
                    passed.push(node.id());
                }
            }
            if !passed.contains(&back.from()) {
                return Err(TopologyError::NoLoop {
                    to: back.to().into(),
                    from: back.from().into(),
                });
            }
        }
        Ok(())
    }

    fn check_or_after(&self) -> Result<(), TopologyError> {
        let place = |id: &str| self.nodes.iter().position(|n| n.id() == id);
        for (i, node) in self.nodes.iter().enumerate() {
            if node
                .or_after()
                .is_some_and(|other| place(other).is_none_or(|j| j <= i))
            {
                return Err(TopologyError::OrAfter(node.id().into()));
            }
        }
        Ok(())
    }

    /// The lines that are no feedback: the way the sound goes the first time.
    fn forward(&self) -> impl Iterator<Item = &Edge> {
        self.edges.iter().filter(|e| !e.is_feedback())
    }

    /// Where the sound of the kind `kind` stops on the way from `node`: a node of its path that is no output and has no line to a
    /// node of this kind, or `node` itself when no source of the kind reaches it.
    fn dead_end<'a>(&'a self, node: &'a Node, kind: Kind) -> Option<&'a str> {
        let path = self.path(kind);
        let end = path.iter().rev().find(|n| {
            !n.is_sink()
                && !self
                    .outputs_of(n.id())
                    .filter(|e| !e.is_feedback())
                    .any(|e| self.node(e.to()).is_some_and(|to| to.serves(kind)))
        });
        match end {
            Some(end) => Some(end.id()),
            None => (!path.iter().any(|n| n.id() == node.id())).then(|| node.id()),
        }
    }

    /// Every node, in signal order.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id() == id)
    }

    /// The lines that flow into a node.
    pub fn inputs_of<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Edge> {
        self.edges.iter().filter(move |e| e.to() == id)
    }

    /// The lines that leave a node: what comes next.
    pub fn outputs_of<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Edge> {
        self.edges.iter().filter(move |e| e.from() == id)
    }

    /// Every node that the sound of a track of the kind `kind` can pass, in signal order: from the track's own sources to the
    /// outputs.
    pub fn path(&self, kind: Kind) -> Vec<&Node> {
        self.reached(
            |n| n.is_source() && n.kinds().contains(&kind),
            |n| n.serves(kind),
        )
    }

    /// The sources that no track has, such as an audio input, in signal order.
    pub fn inputs(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter().filter(|n| n.is_source() && n.is_shared())
    }

    /// Every node that the sound of the source `id` can pass, in signal order.
    pub fn path_from(&self, id: &str) -> Vec<&Node> {
        self.reached(|n| n.id() == id, |_| true)
    }

    /// The nodes that `starts` picks, and all that a line leads to from them, through nodes that `passes` lets it.
    fn reached(
        &self,
        starts: impl Fn(&Node) -> bool,
        passes: impl Fn(&Node) -> bool,
    ) -> Vec<&Node> {
        let mut on: Vec<&str> = self
            .nodes
            .iter()
            .filter(|n| starts(n))
            .map(Node::id)
            .collect();
        let mut next = 0;
        while let Some(&from) = on.get(next) {
            for to in self.edges.iter().filter(|e| e.from() == from).map(Edge::to) {
                if !on.contains(&to) && self.node(to).is_some_and(&passes) {
                    on.push(to);
                }
            }
            next += 1;
        }
        self.nodes.iter().filter(|n| on.contains(&n.id())).collect()
    }

    /// The nodes that all tracks share, in signal order.
    pub fn shared(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter().filter(|n| n.is_shared())
    }
}

fn check_lines(nodes: &[Node], edges: &[Edge]) -> Result<(), TopologyError> {
    let find = |id: &str| nodes.iter().find(|n| n.id() == id);
    for (i, n) in nodes.iter().enumerate() {
        if nodes[..i].iter().any(|o| o.id() == n.id()) {
            return Err(TopologyError::DuplicateNode(n.id().into()));
        }
    }
    for (i, e) in edges.iter().enumerate() {
        let (to, from) = (e.to().to_string(), e.from().to_string());
        let (Some(a), Some(b)) = (find(e.from()), find(e.to())) else {
            return Err(TopologyError::UnknownFrom { to, from });
        };
        if edges[..i].iter().any(|o| o.from == e.from && o.to == e.to) {
            return Err(TopologyError::DuplicateLine { to, from });
        }
        if !a.is_shared() && !b.is_shared() && !a.kinds().iter().any(|k| b.serves(*k)) {
            return Err(TopologyError::KindsNeverMeet { to, from });
        }
    }
    for n in nodes {
        if edges.iter().any(|e| e.to() == n.id()) == n.is_source() {
            return Err(TopologyError::Inputs(n.id().into()));
        }
        // a feedback is no way out
        if edges.iter().any(|e| e.from() == n.id() && !e.is_feedback()) == n.is_sink() {
            return Err(TopologyError::Outputs(n.id().into()));
        }
    }
    Ok(())
}

/// Take, again and again, the first node in the given order whose inputs were all taken.
fn in_signal_order(mut rest: Vec<Node>, edges: &[Edge]) -> Result<Vec<Node>, TopologyError> {
    let mut order: Vec<Node> = Vec::with_capacity(rest.len());
    while !rest.is_empty() {
        let ready = rest.iter().position(|n| {
            edges
                .iter()
                .filter(|e| e.to() == n.id() && !e.is_feedback())
                .all(|e| order.iter().any(|o| o.id() == e.from()))
        });
        match ready {
            Some(i) => order.push(rest.remove(i)),
            None => return Err(TopologyError::Cycle(on_a_loop(&rest, edges))),
        }
    }
    Ok(order)
}

/// A node of a loop among nodes that all wait for another: walk back along waiting inputs until a node repeats.
fn on_a_loop(rest: &[Node], edges: &[Edge]) -> String {
    let mut seen: Vec<&str> = vec![];
    let mut at = rest[0].id();
    while !seen.contains(&at) {
        seen.push(at);
        match edges
            .iter()
            .find(|e| e.to() == at && !e.is_feedback() && rest.iter().any(|n| n.id() == e.from()))
        {
            Some(e) => at = e.from(),
            None => break,
        }
    }
    at.to_string()
}

#[cfg(test)]
mod tests;
