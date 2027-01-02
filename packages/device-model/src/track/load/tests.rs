use super::*;

fn refused(text: &str) -> TrackLoadError {
    DeviceTracks::from_device_toml(text).unwrap_err()
}

#[test]
fn no_data_makes_an_analog_track_written() {
    let text = "[[track]]\nkind = \"analog\"\ncount = 4\nname = \"Track {n}\"\nwrites = true\n";
    assert!(matches!(refused(text), TrackLoadError::Writes(_)));
}

#[test]
fn the_fx_track_must_say_whether_it_is_written() {
    let text = "[[track]]\nkind = \"fx\"\nname = \"FX\"\n";
    assert!(matches!(refused(text), TrackLoadError::Writes(_)));
}

#[test]
fn an_unknown_kind_of_track_is_refused() {
    let text = "[[track]]\nkind = \"cv\"\ncount = 1\nname = \"CV\"\n";
    assert!(matches!(refused(text), TrackLoadError::Word { .. }));
}

#[test]
fn a_part_of_no_track_is_refused() {
    let text = "[[part]]\nid = \"track.amp\"\ntracks = []\nowners = [{ first = 13 }]\nsound_knobs = true\n";
    assert!(matches!(refused(text), TrackLoadError::Parts(_)));
}

#[test]
fn a_part_that_does_not_say_what_its_knobs_are_is_refused() {
    let text = "[[part]]\nid = \"track.amp\"\ntracks = [\"digital\"]\nowners = [{ first = 13 }]\n";
    assert!(matches!(refused(text), TrackLoadError::Toml(_)));
}

/// Safety: the tracks that digikit writes on each device. No analog track and no FX track of the Syntakt is among them.
#[test]
fn every_device_file_writes_only_its_proven_tracks() {
    let devices = [
        ("digitakt-ii", 0..=16u8),
        ("digitone-ii", 0..=16),
        ("syntakt", 0..=7),
    ];
    for (stem, proven) in devices {
        let path = format!("{}/../../devices/{stem}.toml", env!("CARGO_MANIFEST_DIR"));
        let file = DeviceTracks::from_device_toml(&std::fs::read_to_string(path).unwrap()).unwrap();
        let written: Vec<u8> = file
            .tracks()
            .all()
            .filter(|t| t.writable())
            .map(|t| t.number())
            .collect();
        assert_eq!(written, proven.collect::<Vec<_>>(), "{stem}");
    }
}
