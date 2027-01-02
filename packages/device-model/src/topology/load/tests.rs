use super::*;
use crate::topology::{Owner, Proof};

/// The anchors of the made-up device's ports.
fn declared(anchor: &str) -> bool {
    anchor == "dsp.filter"
}

const DEVICE: &str = r#"
[[firmware]]
version = "1.0"
[[track]]
kind = "digital"
count = 2
name = "Track {n}"
[[track]]
kind = "fx"
name = "FX"
writes = true
[[part]]
id = "track.filter"
tracks = ["digital"]
owners = [{ first = 1 }]
sound_knobs = true
"#;

const CHAIN: &str = r#"
[chain]
frames = 32
[[chain.bus]]
id = "master"
format = "f32"
layout = "planar"
channels = 2
[[chain.stage]]
id = "master"
cpu = "sharc"
writes = "master"
[[chain.site]]
id = "master"
stage = "master"
anchor = "a"
serves = "master"
context = "task"
bus = "master"
[chain.slots]
total = 1
send = 0

[topology]
read_on = "1.0"

[[topology.node]]
id = "track.filter"
name = "Filter"
kind = "filter"
stage = "master"
tracks = ["digital"]
part = "track.filter"
set_by = "Routing"
fn = "dsp.filter"
source = true
evidence = "e"

[[topology.node]]
id = "master.module"
name = "Effect"
kind = "filter"
site = "master"
evidence = "e"
from = [{ node = "track.filter", proof = "manual", evidence = "m", open = "a capture" }]

[[topology.node]]
id = "box"
name = "Box"
kind = "filter"
analog = true
sink = true
proof = "none"
open = "a schematic"
evidence = "e"
from = [{ node = "master.module" }]
"#;

#[test]
fn a_node_says_whose_it_is_and_what_is_unproven() {
    let g = Topology::from_toml(CHAIN, DEVICE, &declared).unwrap();
    let filter = g.node("track.filter").unwrap();
    assert_eq!(filter.owner(), Owner::Stock);
    assert_eq!(filter.part(), Some("track.filter"));
    assert_eq!(filter.set_by(), Some("Routing"));
    assert_eq!(filter.function(), Some("dsp.filter"));
    assert!(filter.proof() == Proof::Firmware && !filter.is_analog());
    assert_eq!(g.node("master.module").unwrap().owner(), Owner::ModulePlace);
    let b = g.node("box").unwrap();
    assert!(b.is_analog() && b.proof() == Proof::Neither && b.stage().is_none());
    assert_eq!(b.open(), Some("a schematic"));
    let line = g.inputs_of("master.module").next().unwrap();
    assert_eq!(line.proof(), Proof::Manual);
    assert_eq!(line.open(), Some("a capture"));
}

#[test]
fn a_node_that_says_something_wrong_is_refused_with_its_id() {
    for (from, to, said) in [
        (
            "stage = \"master\"\ntracks",
            "stage = \"gone\"\ntracks",
            "no stage \"gone\"",
        ),
        ("site = \"master\"", "site = \"gone\"", "no site \"gone\""),
        (
            "fn = \"dsp.filter\"",
            "fn = \"dsp.gone\"",
            "no anchor \"dsp.gone\"",
        ),
        (
            "site = \"master\"",
            "stage = \"master\"\nsite = \"master\"",
            "takes its stage from its site",
        ),
        (
            "site = \"master\"",
            "site = \"master\"\nanalog = true",
            "on the analog side",
        ),
        (
            "part = \"track.filter\"",
            "part = \"track.amp\"",
            "no part \"track.amp\"",
        ),
        (
            "tracks = [\"digital\"]\npart",
            "tracks = [\"analog\"]\npart",
            "no \"analog\" track",
        ),
        ("kind = \"filter\"\n", "kind = \"wah\"\n", "no kind \"wah\""),
        (
            "tracks = [\"digital\"]\npart",
            "tracks = [\"fx\"]\npart",
            "is not on these kinds",
        ),
        (
            "stage = \"master\"\ntracks",
            "tracks",
            "only an analog node",
        ),
        (
            "evidence = \"e\"\n\n[[topology.node]]\nid = \"master",
            "evidence = \"\"\n\n[[topology.node]]\nid = \"master",
            "needs its evidence",
        ),
        (
            "proof = \"none\"\nopen = \"a schematic\"",
            "proof = \"none\"",
            "goes with a proof",
        ),
        (
            "proof = \"manual\", evidence = \"m\", open = \"a capture\"",
            "open = \"a capture\"",
            "goes with a proof",
        ),
        ("evidence = \"m\", ", "", "needs its evidence"),
        (
            "node = \"master.module\"",
            "node = \"master.module\", feedback = true",
            "needs its evidence",
        ),
        (
            "sink = true",
            "sink = true\nposition = 1",
            "unknown field `position`",
        ),
        ("proof = \"none\"", "proof = \"guess\"", "proof is"),
        (
            "node = \"master.module\"",
            "node = \"nowhere\"",
            "which is no node",
        ),
    ] {
        assert!(CHAIN.contains(from), "the file has no \"{from}\"");
        let text = CHAIN.replacen(from, to, 1);
        let error = Topology::from_toml(&text, DEVICE, &declared)
            .unwrap_err()
            .to_string();
        assert!(error.contains(said), "{said}: {error}");
    }
}

#[test]
fn the_facts_name_a_release_of_the_device() {
    for (from, to) in [
        ("read_on = \"1.0\"", ""),
        ("read_on = \"1.0\"", "read_on = \"2.0\""),
    ] {
        let text = CHAIN.replacen(from, to, 1);
        let error = Topology::from_toml(&text, DEVICE, &declared)
            .unwrap_err()
            .to_string();
        assert!(error.contains("read_on"), "{error}");
    }
    let topology = Topology::from_toml(CHAIN, DEVICE, &declared).unwrap();
    assert_eq!(topology.read_on(), "1.0");
}

#[test]
fn what_does_not_fit_the_chain_and_the_device_is_refused() {
    // a second, later stage, and an analog kind of track without a node
    let late = CHAIN
        .replace(
            "[[chain.site]]",
            "[[chain.stage]]\nid = \"late\"\ncpu = \"sharc\"\n[[chain.site]]",
        )
        .replace("stage = \"master\"\ntracks", "stage = \"late\"\ntracks");
    let two_kinds = DEVICE.replace(
        "[[track]]\nkind = \"fx\"",
        "[[track]]\nkind = \"analog\"\ncount = 1\nname = \"A{n}\"\n[[track]]\nkind = \"fx\"",
    );
    for (chain, device, said) in [
        (late.as_str(), DEVICE, "from a later stage"),
        (
            CHAIN,
            two_kinds.as_str(),
            "no node for a track of the kind Analog",
        ),
    ] {
        let error = Topology::from_toml(chain, device, &declared)
            .unwrap_err()
            .to_string();
        assert!(error.contains(said), "{said}: {error}");
    }
}

#[test]
fn a_module_place_takes_the_stage_of_its_site() {
    let g = Topology::from_toml(CHAIN, DEVICE, &declared).unwrap();
    assert_eq!(g.node("master.module").unwrap().stage(), Some("master"));
}

#[test]
fn every_track_of_every_device_file_reaches_an_output() {
    let devices = concat!(env!("CARGO_MANIFEST_DIR"), "/../../devices");
    let mut seen = 0;
    for entry in std::fs::read_dir(devices).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix("-chain.toml") else {
            continue;
        };
        let chain = std::fs::read_to_string(&path).unwrap();
        let device = std::fs::read_to_string(format!("{devices}/{stem}.toml")).unwrap();
        // the loader refuses a node with no way in or out that is no source or output, and a cost group that names no node
        let topology = Topology::from_toml(&chain, &device, &|_| true)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let tracks = DeviceTracks::from_device_toml(&device).unwrap();
        for track in tracks.tracks().all().filter(|t| t.kind().has_sound()) {
            let path = topology.path(track.kind());
            assert!(
                path.iter().any(|n| n.is_sink()),
                "{name}: track {}",
                track.number()
            );
        }
        seen += 1;
    }
    assert!(seen > 0);
}
