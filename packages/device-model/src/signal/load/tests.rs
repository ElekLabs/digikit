use super::*;
use crate::signal::Owner;

const DEVICE: &str = r#"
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

[[signal.node]]
id = "track.filter"
name = "Filter"
stage = "master"
tracks = ["digital"]
part = "track.filter"
set_by = "Routing"
source = true
evidence = "e"

[[signal.node]]
id = "master.module"
name = "Effect"
stage = "master"
site = "master"
evidence = "e"
from = [{ node = "track.filter", checked = false, open = "a capture" }]

[[signal.node]]
id = "box"
name = "Box"
analog = true
sink = true
checked = false
open = "a schematic"
evidence = "e"
from = [{ node = "master.module" }]
"#;

#[test]
fn a_node_says_whose_it_is_and_what_is_unproven() {
    let g = SignalGraph::from_toml(CHAIN, DEVICE).unwrap();
    let filter = g.node("track.filter").unwrap();
    assert_eq!(filter.owner(), Owner::Stock);
    assert_eq!(filter.part(), Some("track.filter"));
    assert_eq!(filter.set_by(), Some("Routing"));
    assert!(filter.is_checked() && !filter.is_analog());
    assert_eq!(g.node("master.module").unwrap().owner(), Owner::ModulePlace);
    let b = g.node("box").unwrap();
    assert!(b.is_analog() && !b.is_checked() && b.stage().is_none());
    assert_eq!(b.open(), Some("a schematic"));
    let line = g.inputs_of("master.module").next().unwrap();
    assert!(!line.is_checked());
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
            "part = \"track.filter\"",
            "part = \"track.amp\"",
            "no part \"track.amp\"",
        ),
        (
            "tracks = [\"digital\"]\npart",
            "tracks = [\"analog\"]\npart",
            "no \"analog\" track",
        ),
        (
            "tracks = [\"digital\"]\npart",
            "tracks = [\"fx\"]\npart",
            "is not on these kinds",
        ),
        ("analog = true\n", "", "only an analog node has no stage"),
        (
            "evidence = \"e\"\n\n[[signal.node]]\nid = \"master",
            "evidence = \"\"\n\n[[signal.node]]\nid = \"master",
            "needs its evidence",
        ),
        (
            "checked = false\nopen = \"a schematic\"",
            "checked = false",
            "go together",
        ),
        (
            ", checked = false, open = \"a capture\"",
            ", open = \"a capture\"",
            "go together",
        ),
        (
            "node = \"master.module\"",
            "node = \"nowhere\"",
            "which is no node",
        ),
    ] {
        assert!(CHAIN.contains(from), "the file has no \"{from}\"");
        let text = CHAIN.replacen(from, to, 1);
        let error = SignalGraph::from_toml(&text, DEVICE)
            .unwrap_err()
            .to_string();
        assert!(error.contains(said), "{said}: {error}");
    }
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
        let graph =
            SignalGraph::from_toml(&chain, &device).unwrap_or_else(|e| panic!("{name}: {e}"));
        let tracks = DeviceTracks::from_device_toml(&device).unwrap();
        for track in tracks.tracks().all().filter(|t| t.kind().has_sound()) {
            let path = graph.path(track.kind());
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
