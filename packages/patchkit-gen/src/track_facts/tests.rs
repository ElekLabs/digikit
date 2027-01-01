use super::*;

const FILE: &str = r#"
[[track]]
kind = "digital"
count = 8
name = "Track {n}"
[[track]]
kind = "analog"
count = 4
name = "Track {n}"
[[track]]
kind = "fx"
name = "FX"
writes = false
[[part]]
id = "track.machine"
tracks = ["digital"]
owners = [{ first = 0, count = 45, by = "machine" }]
[[part]]
id = "track.lfo1"
tracks = ["digital"]
owners = [{ first = 59 }]
[[part]]
id = "track.amp"
tracks = ["digital"]
owners = [{ first = 45 }]
[[part]]
id = "analog.amp"
tracks = ["analog"]
owners = [{ first = 54 }]
"#;

#[test]
fn an_unwritten_fx_track_gives_no_limit_and_the_analog_parts_no_knob() {
    let facts = TrackFacts::read("x", FILE).unwrap();
    assert_eq!(
        (facts.sound_tracks(), facts.written_sound_tracks(), facts.written_fx_track()),
        (12, 8, None)
    );
    assert_eq!(
        facts.knob_owners("x").unwrap(),
        Some(KnobOwners {
            machine_owners: 45,
            filter: None,
            common: vec![45, 59],
        })
    );
}

#[test]
fn digital_tracks_behind_analog_ones_are_refused() {
    let text = "[[track]]\nkind = \"analog\"\ncount = 4\nname = \"Track {n}\"\n\
                [[track]]\nkind = \"digital\"\ncount = 8\nname = \"Track {n}\"\n";
    assert!(TrackFacts::read("x", text).is_err());
}

/// The knobs that device-knobs finds on a track of each device: a change of a device file that moves one shows here.
#[test]
fn the_device_files_give_the_knob_owners_of_each_device() {
    let owners = |stem: &str| {
        let path = format!("{}/../../devices/{stem}.toml", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(path).unwrap();
        let facts = TrackFacts::read(stem, &text).unwrap();
        let k = facts.knob_owners(stem).unwrap().unwrap();
        (k.machine_owners, k.filter, k.common)
    };
    assert_eq!(
        owners("digitakt-ii"),
        (7, Some((7, 6)), vec![13, 15, 16, 17, 28, 29, 30])
    );
    assert_eq!(
        owners("digitone-ii"),
        (4, Some((5, 6)), vec![11, 13, 14, 15, 26, 27, 28])
    );
    assert_eq!(owners("syntakt"), (45, None, vec![45, 47, 48, 59, 60]));
}
