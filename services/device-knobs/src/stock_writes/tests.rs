use super::{kit_restored, kit_written, sound_written};
use crate::fake::{FakeHost, DATA, FACTS, SOUNDS, SOUNDS_OFF};
use crate::{DeviceKnobs, Host};
use dkrt_abi::parameter::Track;
use dkrt_test_support::FakeCore;

fn counts(knobs: &DeviceKnobs<FakeHost>) -> [u32; 3] {
    let core = FakeCore::new();
    [0, 1, 7].map(|t| knobs.sound_replacements(&core, Track(t)).unwrap())
}

#[test]
fn a_written_sound_counts_for_its_track() {
    let knobs = DeviceKnobs::new(FakeHost::new(), FACTS);
    sound_written(knobs.host(), 8, SOUNDS + 4);
    assert_eq!(counts(&knobs), [0, 1, 0]);
}

#[test]
fn a_sound_of_no_track_counts_nothing() {
    let knobs = DeviceKnobs::new(FakeHost::new(), FACTS);
    for sound in [0, 0x1234, knobs.host().track_sound(8)] {
        sound_written(knobs.host(), 8, sound);
    }
    assert_eq!(counts(&knobs), [0, 0, 0]);
}

#[test]
fn a_kit_counts_for_every_track_of_that_kit_alone() {
    let knobs = DeviceKnobs::new(FakeHost::new(), FACTS);
    kit_written(knobs.host(), DATA + 0x200);
    assert_eq!(counts(&knobs), [0, 0, 0], "a kit that is not live");
    knobs.host().kit.set(0x200 + SOUNDS_OFF);
    assert_eq!(counts(&knobs), [1, 1, 1], "that kit is the live one now");
}

#[test]
fn an_undo_counts_only_when_it_writes_another_kit() {
    let knobs = DeviceKnobs::new(FakeHost::new(), FACTS);
    // the live kit's record
    let record = DATA + 0x100;
    kit_restored(knobs.host(), record, &[1, 2], &[1, 2]);
    assert_eq!(counts(&knobs), [0, 0, 0]);
    kit_restored(knobs.host(), record, &[1, 2], &[1, 3]);
    assert_eq!(counts(&knobs), [1, 1, 1]);
}

#[test]
fn a_reload_of_the_service_keeps_every_number() {
    use dkrt_abi::provider::State;
    let core = FakeCore::new();
    let mut old = DeviceKnobs::new(FakeHost::new(), FACTS);
    sound_written(old.host(), 8, SOUNDS);
    kit_written(old.host(), DATA + 0x100);
    let before = counts(&old);
    let mut bytes = vec![0; State::<FakeCore>::export_max(&old, &core)];
    let len = old.export(&core, &mut bytes);
    // the new copy of the file has counts of its own, all 0
    let mut new = DeviceKnobs::new(FakeHost::new(), FACTS);
    assert_eq!(new.import(&core, Some(&bytes[..len])), Ok(()));
    assert_eq!((counts(&new), before), ([2, 1, 1], [2, 1, 1]));
}
