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

#[test]
fn owner_numbers_above_255_are_refused_with_the_part() {
    let text = "[[part]]\nid = \"track.amp\"\ntracks = [\"digital\"]\nowners = [{ first = 250, count = 10 }]\nsound_knobs = true\n";
    let refusal = refused(text).to_string();
    assert!(refusal.contains("track.amp"), "{refusal}");
}

#[test]
fn an_owner_without_a_count_is_one_owner() {
    let text = "[[part]]\nid = \"track.amp\"\ntracks = [\"digital\"]\nowners = [{ first = 13 }]\nsound_knobs = true\n";
    let file = DeviceTracks::from_device_toml(text).unwrap();
    let parts = file.parts();
    assert_eq!(parts.all().next().unwrap().owners()[0].count(), 1);
}

/// Each device file that lists tracks, by its name.
fn devices_with_tracks() -> Vec<(String, DeviceTracks)> {
    let folder = format!("{}/../../devices", env!("CARGO_MANIFEST_DIR"));
    let mut devices = vec![];
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "toml") {
            continue;
        }
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(path).unwrap();
        let file = DeviceTracks::from_device_toml(&text).unwrap_or_else(|e| panic!("{stem}: {e}"));
        if file.tracks().track(0).is_some() {
            devices.push((stem, file));
        }
    }
    assert!(devices.len() >= 3, "the walk found too few devices");
    devices
}

/// Safety, for each device: digikit writes no analog track; what it writes is a digital track or an FX track that says so.
#[test]
fn no_device_file_writes_an_analog_track() {
    for (device, file) in devices_with_tracks() {
        for track in file.tracks().all().filter(|t| t.writable()) {
            let kind = track.kind();
            let number = track.number();
            assert!(
                matches!(kind, Kind::Digital | Kind::Fx),
                "{device}: track {number} is {kind:?}"
            );
        }
    }
}

/// Safety: on the Syntakt only the eight digital tracks are proven. Not the analog tracks (8 to 11), not the FX track (12).
#[test]
fn the_syntakt_writes_its_digital_tracks_only() {
    let devices = devices_with_tracks();
    let (_, file) = devices.iter().find(|(d, _)| d == "syntakt").unwrap();
    let written: Vec<u8> = file
        .tracks()
        .all()
        .filter(|t| t.writable())
        .map(|t| t.number())
        .collect();
    assert_eq!(written, [0, 1, 2, 3, 4, 5, 6, 7]);
}
