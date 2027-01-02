//! The topology of every device with a chain file, for code that cannot read one: the Workbench draws it. It holds the nodes in
//! signal order, the lines, and the path of each kind of track, so that its readers ask nothing of their own (`patchkit gen`).

use crate::devgen::GenFile;
use crate::error::*;
use dkdevice_model::topology::{Edge, Node, Owner, Topology};
use dkdevice_model::track::Kind;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const OUT: &str = "packages/devices/src/gen/topology.json";

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Digital => "digital",
        Kind::Analog => "analog",
        Kind::Fx => "fx",
    }
}

fn node(n: &Node) -> Value {
    let owner = match n.owner() {
        Owner::Stock => "stock",
        Owner::ModulePlace => "modulePlace",
    };
    let mut o = json!({
        "id": n.id(),
        "name": n.name(),
        "tracks": n.kinds().iter().map(|k| kind_name(*k)).collect::<Vec<_>>(),
        "owner": owner,
        "analog": n.is_analog(),
        "proof": n.proof().name(),
    });
    for (key, value) in [
        ("part", n.part()),
        ("site", n.site()),
        ("setBy", n.set_by()),
        ("orAfter", n.or_after()),
        ("fn", n.function()),
        ("open", n.open()),
    ] {
        if let Some(value) = value {
            o[key] = value.into();
        }
    }
    o
}

fn edge(e: &Edge) -> Value {
    let mut o = json!({ "from": e.from(), "to": e.to(), "proof": e.proof().name() });
    if e.is_feedback() {
        o["feedback"] = true.into();
    }
    if let Some(open) = e.open() {
        o["open"] = open.into();
    }
    o
}

fn device(topology: &Topology) -> Value {
    let mut paths = Map::new();
    for kind in Kind::ALL {
        let path: Vec<&str> = topology.path(kind).iter().map(|n| n.id()).collect();
        if !path.is_empty() {
            paths.insert(kind_name(kind).into(), path.into());
        }
    }
    json!({
        "nodes": topology.nodes().iter().map(node).collect::<Vec<_>>(),
        "edges": topology.edges().iter().map(edge).collect::<Vec<_>>(),
        "paths": paths,
        "shared": topology.shared().map(Node::id).collect::<Vec<_>>(),
    })
}

/// The file with the topology of every device, by the stem of its chain file.
pub fn file(topologies: &BTreeMap<String, Topology>) -> Result<GenFile> {
    let devices: BTreeMap<&String, Value> = topologies
        .iter()
        .map(|(stem, t)| (stem, device(t)))
        .collect();
    let text = serde_json::to_string_pretty(&devices).map_err(|e| err!("{OUT}: {e}"))?;
    Ok((OUT.to_string(), format!("{text}\n")))
}
