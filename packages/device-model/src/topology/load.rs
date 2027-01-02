//! The loader of the `[[topology.node]]` tables of a chain file, checked against the chain's stages and sites and the device's parts.

use super::{Edge, Node, NodeKind, Proof, Topology, TopologyError};
use crate::chain::{ChainData, LoadError};
use crate::track::{DeviceTracks, Kind, TrackLoadError};
use serde::Deserialize;
use std::fmt;

/// Why the topology of a device did not load.
#[derive(Debug)]
pub enum TopologyLoadError {
    Chain(LoadError),
    Tracks(TrackLoadError),
    /// A node that says something wrong; the text names it.
    Node(String),
    Topology(TopologyError),
}

impl fmt::Display for TopologyLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TopologyLoadError::Chain(e) => write!(f, "{e}"),
            TopologyLoadError::Tracks(e) => write!(f, "{e}"),
            TopologyLoadError::Node(e) => write!(f, "[[topology.node]] {e}"),
            TopologyLoadError::Topology(e) => write!(f, "[[topology.node]] {e}"),
        }
    }
}

impl std::error::Error for TopologyLoadError {}

/// The `[topology]` table of a chain file.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Table {
    /// The OS release of the device on which the facts were read.
    read_on: Option<String>,
    #[serde(default)]
    node: Vec<NodeRow>,
}

impl Table {
    /// Whether the table has a node of this id (a cost group names its nodes).
    pub(crate) fn has(&self, id: &str) -> bool {
        self.node.iter().any(|n| n.id == id)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeRow {
    id: String,
    name: String,
    kind: String,
    stage: Option<String>,
    #[serde(default)]
    tracks: Vec<String>,
    part: Option<String>,
    site: Option<String>,
    set_by: Option<String>,
    #[serde(default)]
    analog: bool,
    #[serde(default)]
    source: bool,
    #[serde(default)]
    sink: bool,
    or_after: Option<String>,
    #[serde(rename = "fn")]
    function: Option<String>,
    proof: Option<String>,
    evidence: String,
    open: Option<String>,
    #[serde(default)]
    from: Vec<FromRow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FromRow {
    node: String,
    #[serde(default)]
    feedback: bool,
    proof: Option<String>,
    /// A line read from the firmware needs none of its own: the evidence of its two nodes holds it.
    evidence: Option<String>,
    open: Option<String>,
}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    topology: Table,
}

#[derive(Deserialize)]
struct Releases {
    #[serde(default)]
    firmware: Vec<Release>,
}

#[derive(Deserialize)]
struct Release {
    version: String,
}

/// The release of the facts is one that the device file lists.
fn read_on(word: Option<String>, device_file: &str) -> Result<String, TopologyLoadError> {
    let releases: Releases =
        toml::from_str(device_file).map_err(|e| TopologyLoadError::Node(e.to_string()))?;
    word.filter(|word| releases.firmware.iter().any(|r| &r.version == word))
        .ok_or_else(|| {
            TopologyLoadError::Node(
                "[topology] read_on = \"the OS release of the facts\", one of the device file"
                    .into(),
            )
        })
}

/// A fact that was not read from the firmware says what would settle it there, and one that was has nothing open.
fn settled(
    id: &str,
    word: &Option<String>,
    open: &Option<String>,
) -> Result<Proof, TopologyLoadError> {
    let refuse = |why: &str| Err(TopologyLoadError::Node(format!("{id}: {why}")));
    let proof = match word {
        None => Proof::Firmware,
        Some(word) => match Proof::from_name(word) {
            Some(proof) => proof,
            None => return refuse("proof is \"firmware\", \"manual\" or \"none\""),
        },
    };
    if (proof == Proof::Firmware) == open.is_some() {
        return refuse(
            "open = \"what would settle it\" goes with a proof that is not the firmware",
        );
    }
    Ok(proof)
}

impl Topology {
    /// Read the topology from a chain file (`devices/<stem>-chain.toml`) and its device file. `declared` says whether the ports of
    /// this device have an anchor of a name.
    pub fn from_toml(
        chain: &str,
        device_file: &str,
        declared: &dyn Fn(&str) -> bool,
    ) -> Result<Topology, TopologyLoadError> {
        let data = ChainData::from_chain_toml(chain).map_err(TopologyLoadError::Chain)?;
        let stages = data.chain().map_err(TopologyLoadError::Chain)?;
        let device =
            DeviceTracks::from_device_toml(device_file).map_err(TopologyLoadError::Tracks)?;
        let (tracks, parts) = (device.tracks(), device.parts());
        let file: File =
            toml::from_str(chain).map_err(|e| TopologyLoadError::Node(e.to_string()))?;
        let read_on = read_on(file.topology.read_on, device_file)?;
        let (mut nodes, mut edges) = (vec![], vec![]);
        for row in file.topology.node {
            let id = row.id;
            let refuse = |why: String| Err(TopologyLoadError::Node(format!("{id}: {why}")));
            let mut kinds = vec![];
            for word in &row.tracks {
                match Kind::from_name(word) {
                    Some(k) if tracks.count_of(k) > 0 => kinds.push(k),
                    _ => return refuse(format!("the device has no \"{word}\" track")),
                }
            }
            let Some(kind) = NodeKind::from_name(&row.kind) else {
                return refuse(format!("no kind \"{}\"", row.kind));
            };
            let proof = settled(&id, &row.proof, &row.open)?;
            let stage = match (row.stage, &row.site) {
                (Some(_), Some(_)) => {
                    return refuse("a module place takes its stage from its site".into());
                }
                (None, Some(_)) if row.analog => {
                    return refuse("no module of ours sits on the analog side".into());
                }
                (None, Some(site)) => match stages.sites().iter().find(|s| s.id() == site) {
                    Some(s) => Some(s.stage().to_string()),
                    None => return refuse(format!("the chain has no site \"{site}\"")),
                },
                (Some(s), None) if stages.stage(&s).is_none() => {
                    return refuse(format!("the chain has no stage \"{s}\""));
                }
                (None, None) if !row.analog && proof == Proof::Firmware => {
                    return refuse(
                        "only an analog node, or one not read from the firmware, has no stage"
                            .into(),
                    );
                }
                (stage, None) => stage,
            };
            if let Some(part) = &row.part {
                let Some(p) = parts.all().find(|p| p.id() == part) else {
                    return refuse(format!("the device has no part \"{part}\""));
                };
                if !kinds.iter().all(|k| p.is_on(*k)) {
                    return refuse(format!(
                        "the part \"{part}\" is not on these kinds of track"
                    ));
                }
            }
            if let Some(anchor) = &row.function
                && !declared(anchor)
            {
                return refuse(format!(
                    "the ports of the device have no anchor \"{anchor}\""
                ));
            }
            if row.evidence.is_empty() {
                return refuse("a fact needs its evidence".into());
            }
            for f in row.from {
                let line = format!("{} -> {id}", f.node);
                let proof = settled(&line, &f.proof, &f.open)?;
                if (f.feedback || proof != Proof::Firmware)
                    && f.evidence.as_deref().is_none_or(str::is_empty)
                {
                    return Err(TopologyLoadError::Node(format!(
                        "{line}: a line of the manual or of a feedback needs its evidence"
                    )));
                }
                edges.push(Edge {
                    feedback: f.feedback,
                    proof,
                    from: f.node,
                    to: id.clone(),
                    open: f.open,
                });
            }
            nodes.push(Node {
                id,
                name: row.name,
                kind,
                stage,
                kinds,
                part: row.part,
                site: row.site,
                set_by: row.set_by,
                analog: row.analog,
                source: row.source,
                sink: row.sink,
                function: row.function,
                or_after: row.or_after,
                proof,
                evidence: row.evidence,
                open: row.open,
            });
        }
        // A stage of the chain runs after the ones before it, so no line leads back to an earlier one.
        let order = |id: &str| {
            let stage = nodes.iter().find(|n| n.id == id)?.stage.as_deref()?;
            stages.stages().iter().position(|s| s.id() == stage)
        };
        for e in edges.iter().filter(|e| !e.feedback) {
            if let (Some(from), Some(to)) = (order(&e.from), order(&e.to))
                && from > to
            {
                return Err(TopologyLoadError::Node(format!(
                    "{} -> {}: a line from a later stage to an earlier one",
                    e.from, e.to
                )));
            }
        }
        for kind in Kind::ALL {
            if kind.has_sound()
                && tracks.count_of(kind) > 0
                && !nodes.iter().any(|n| n.kinds.contains(&kind))
            {
                return Err(TopologyLoadError::Node(format!(
                    "no node for a track of the kind {kind:?}"
                )));
            }
        }
        Topology::build(nodes, edges)
            .map(|topology| topology.with_read_on(read_on))
            .map_err(TopologyLoadError::Topology)
    }
}

#[cfg(test)]
mod tests;
