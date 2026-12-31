use std::fs;

use super::{MachineAdapter, Manifest, machine_params};

#[test]
fn a_voice_reads_the_neutral_knob_of_a_parameter_on_the_tune_slot_whatever_its_row() {
    let dir = std::env::temp_dir().join(format!("dsp-tune-{}", std::process::id()));
    fs::create_dir_all(dir.join("build/gen")).unwrap();
    let param = |id: &str| serde_json::json!({"id": id, "min": 0, "max": 32512, "default": 0, "template": 238});
    let gallery = serde_json::json!({
        "machines": [{"id": "m", "devices": {"xx": {"knobs": [{"param": "pitch"}, {"param": "smp"}]}}}],
        "params": {"xx": [param("smp"), param("pitch")]},
    });
    fs::write(dir.join("build/gen/gallery.json"), gallery.to_string()).unwrap();
    let manifest: Manifest = toml::from_str(
        "[module]\nid = \"a/m\"\nname = \"M\"\ncategory = \"m\"\nauthor = \"a\"\nversion = \"1.0\"\ntype = \"machine\"\nstatus = \"experimental\"\nsummary = \"s\"",
    )
    .unwrap();
    let adapter: MachineAdapter =
        toml::from_str("voice_unit = \"track\"\ntune_slot = 0\nparam_slots = [1, 2]").unwrap();
    let params = machine_params(&dir, "a/m", "xx", &manifest, 0, &adapter);
    fs::remove_dir_all(&dir).unwrap();
    let voice_knobs: Vec<_> = params.unwrap().iter().map(|p| p.voice_knob).collect();
    assert_eq!(voice_knobs, [Some(2), None]);
}
