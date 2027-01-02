//! The loader of the `[[signal.node]]` tables of a chain file, checked against the chain's stages and sites and the device's parts.

use super::{Edge, GraphError, Node, SignalGraph};
use crate::chain::{ChainData, LoadError};
use crate::track::{DeviceTracks, Kind, TrackLoadError};
use serde::Deserialize;
use std::fmt;

/// Why the signal path of a device did not load.
#[derive(Debug)]
pub enum SignalLoadError {
    Chain(LoadError),
    Tracks(TrackLoadError),
    /// A node that says something wrong; the text names it.
    Node(String),
    Graph(GraphError),
}

impl fmt::Display for SignalLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SignalLoadError::Chain(e) => write!(f, "{e}"),
            SignalLoadError::Tracks(e) => write!(f, "{e}"),
            SignalLoadError::Node(e) => write!(f, "[[signal.node]] {e}"),
            SignalLoadError::Graph(e) => write!(f, "[[signal.node]] {e}"),
        }
    }
}

impl std::error::Error for SignalLoadError {}

/// The `[signal]` table of a chain file.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Table {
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
    checked: Option<bool>,
    evidence: String,
    open: Option<String>,
    #[serde(default)]
    from: Vec<FromRow>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FromRow {
    node: String,
    checked: Option<bool>,
    open: Option<String>,
}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    signal: Table,
}

/// An unproven fact says what would settle it, and a proven one has nothing open.
fn settled(
    id: &str,
    checked: Option<bool>,
    open: &Option<String>,
) -> Result<bool, SignalLoadError> {
    let checked = checked.unwrap_or(true);
    if checked == open.is_some() {
        return Err(SignalLoadError::Node(format!(
            "{id}: checked = false and open = \"what would settle it\" go together"
        )));
    }
    Ok(checked)
}

impl SignalGraph {
    /// Read the signal path from a chain file (`devices/<stem>-chain.toml`) and its device file.
    pub fn from_toml(chain: &str, device: &str) -> Result<SignalGraph, SignalLoadError> {
        let data = ChainData::from_chain_toml(chain).map_err(SignalLoadError::Chain)?;
        let stages = data.chain().map_err(SignalLoadError::Chain)?;
        let device = DeviceTracks::from_device_toml(device).map_err(SignalLoadError::Tracks)?;
        let (tracks, parts) = (device.tracks(), device.parts());
        let file: File = toml::from_str(chain).map_err(|e| SignalLoadError::Node(e.to_string()))?;
        let (mut nodes, mut edges) = (vec![], vec![]);
        for row in file.signal.node {
            let id = row.id;
            let refuse = |why: String| Err(SignalLoadError::Node(format!("{id}: {why}")));
            let mut kinds = vec![];
            for word in &row.tracks {
                match Kind::from_name(word) {
                    Some(k) if tracks.count_of(k) > 0 => kinds.push(k),
                    _ => return refuse(format!("the device has no \"{word}\" track")),
                }
            }
            match &row.stage {
                Some(s) if stages.stage(s).is_none() => {
                    return refuse(format!("the chain has no stage \"{s}\""));
                }
                None if !row.analog => return refuse("only an analog node has no stage".into()),
                _ => {}
            }
            if let Some(site) = &row.site
                && !stages.sites().iter().any(|s| s.id() == site)
            {
                return refuse(format!("the chain has no site \"{site}\""));
            }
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
            if row.evidence.is_empty() {
                return refuse("a fact needs its evidence".into());
            }
            let checked = settled(&id, row.checked, &row.open)?;
            for f in row.from {
                let line = format!("{} -> {id}", f.node);
                edges.push(Edge {
                    checked: settled(&line, f.checked, &f.open)?,
                    from: f.node,
                    to: id.clone(),
                    open: f.open,
                });
            }
            nodes.push(Node {
                id,
                name: row.name,
                stage: row.stage,
                kinds,
                part: row.part,
                site: row.site,
                set_by: row.set_by,
                analog: row.analog,
                source: row.source,
                sink: row.sink,
                checked,
                evidence: row.evidence,
                open: row.open,
            });
        }
        SignalGraph::build(nodes, edges).map_err(SignalLoadError::Graph)
    }
}

#[cfg(test)]
mod tests;
