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
    let text = "[[part]]\nid = \"track.amp\"\ntracks = []\nowners = [{ first = 13 }]\n";
    assert!(matches!(refused(text), TrackLoadError::Parts(_)));
}

/// The one check that the three device files and the model agree: what each answers for its tracks and for one knob.
#[test]
fn every_device_file_answers_for_its_tracks_and_parts() {
    // file, tracks with a sound, of them written, FX track, FX written, an owner and its part
    let devices = [
        ("digitakt-ii", 16, 16, 16, true, 13, "track.amp"),
        ("digitone-ii", 16, 16, 16, true, 5, "track.filter"),
        ("syntakt", 12, 8, 12, false, 53, "analog.filter"),
    ];
    for (stem, sound, written, fx, fx_written, owner, part) in devices {
        let path = format!("{}/../../devices/{stem}.toml", env!("CARGO_MANIFEST_DIR"));
        let file = DeviceTracks::from_device_toml(&std::fs::read_to_string(path).unwrap()).unwrap();
        let tracks = file.tracks();
        assert_eq!(
            (
                tracks.sound_tracks(),
                tracks.written_sound_tracks(),
                tracks.fx_track(),
                tracks.writable(fx),
                file.parts().part_of(owner).map(Part::id),
            ),
            (sound, Some(written), Some(fx), fx_written, Some(part)),
            "{stem}"
        );
    }
}
