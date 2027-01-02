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
sound_knobs = true
[[part]]
id = "track.lfo1"
tracks = ["digital"]
owners = [{ first = 59 }]
sound_knobs = true
[[part]]
id = "track.amp"
tracks = ["digital"]
owners = [{ first = 45 }]
sound_knobs = true
[[part]]
id = "analog.amp"
tracks = ["analog"]
owners = [{ first = 54 }]
sound_knobs = true
"#;

#[test]
fn an_unwritten_fx_track_gives_no_limit_and_the_analog_parts_no_knob() {
    let facts = TrackFacts::read("x", FILE, true).unwrap();
    assert_eq!(
        (
            facts.sound_count(),
            facts.machine_tracks(),
            facts.written_fx_track()
        ),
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
fn a_part_without_knobs_of_a_sound_gives_device_knobs_nothing() {
    let part = "[[part]]\nid = \"track.trig\"\ntracks = [\"digital\"]\nowners = [{ first = 62 }]\nsound_knobs = false\n";
    let facts = TrackFacts::read("x", &format!("{FILE}{part}"), true).unwrap();
    assert_eq!(facts.knob_owners("x").unwrap().unwrap().common, [45, 59]);
}

#[test]
fn digital_tracks_behind_analog_ones_are_refused() {
    let text = "[[track]]\nkind = \"analog\"\ncount = 4\nname = \"Track {n}\"\n\
                [[track]]\nkind = \"digital\"\ncount = 8\nname = \"Track {n}\"\n";
    assert!(TrackFacts::read("x", text, false).is_err());
}

/// Safety: one changed line must not make digikit write the analog hardware of a device with a peer DSP.
#[test]
fn one_line_cannot_make_analog_hardware_writable() {
    for (line, edit) in [
        ("kind = \"analog\"", "kind = \"digital\""),
        ("count = 8", "count = 12"),
        ("writes = false", "writes = true"),
    ] {
        assert!(
            TrackFacts::read("x", &FILE.replace(line, edit), true).is_err(),
            "{edit}"
        );
    }
}

#[test]
fn a_second_range_picked_by_the_filter_type_is_refused_with_what_to_extend() {
    let part = "[[part]]\nid = \"track.filter\"\ntracks = [\"digital\"]\n\
                owners = [{ first = 61, count = 6, by = \"filter\" }, { first = 70, count = 2, by = \"filter\" }]\nsound_knobs = true\n";
    let facts = TrackFacts::read("x", &format!("{FILE}{part}"), true).unwrap();
    let refusal = facts.knob_owners("x").unwrap_err().to_string();
    assert!(refusal.contains("KnobFacts"), "{refusal}");
}

/// Safety: no knob that device-knobs finds on a digital track is a knob of an analog track, on any device.
#[test]
fn no_device_file_gives_device_knobs_an_owner_of_an_analog_part() {
    for (stem, peer_dsp) in [
        ("digitakt-ii", false),
        ("digitone-ii", false),
        ("syntakt", true),
    ] {
        let path = format!("{}/../../devices/{stem}.toml", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(path).unwrap();
        let facts = TrackFacts::read(stem, &text, peer_dsp).unwrap();
        let knobs = facts.knob_owners(stem).unwrap().unwrap();
        let analog: Vec<u8> = facts
            .device_tracks()
            .parts()
            .all()
            .filter(|p| p.is_on(Kind::Analog))
            .flat_map(|p| p.owners())
            .flat_map(|o| o.first()..o.first() + o.count())
            .collect();
        for owner in analog {
            let by_machine = owner < knobs.machine_owners;
            assert!(
                !by_machine && !knobs.common.contains(&owner),
                "{stem} {owner}"
            );
        }
    }
}
