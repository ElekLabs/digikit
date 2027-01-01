use super::{kit_restored, kit_written, sound_written};
use crate::fake::{FakeHost, DATA, FACTS, SOUNDS, SOUNDS_OFF, STRIDE};
use crate::{DeviceKnobs, Host};
use dkrt_test_support::FakeCore;

fn knobs() -> DeviceKnobs<FakeHost> {
    DeviceKnobs::new(FakeHost::new(), FACTS)
}

fn marked(knobs: &DeviceKnobs<FakeHost>) -> u32 {
    let core = FakeCore::new();
    knobs.replaced(&core, knobs.host().live_kit()).unwrap()
}

#[test]
fn a_written_sound_marks_its_track() {
    let knobs = knobs();
    sound_written(knobs.host(), 8, SOUNDS + 4);
    assert_eq!(marked(&knobs), 1 << 1);
}

#[test]
fn a_sound_of_no_track_marks_nothing() {
    let knobs = knobs();
    for sound in [0, 0x1234, knobs.host().track_sound(8)] {
        sound_written(knobs.host(), 8, sound);
    }
    assert_eq!(marked(&knobs), 0);
}

#[test]
fn a_kit_marks_every_track_of_that_kit_alone() {
    let knobs = knobs();
    kit_written(knobs.host(), DATA + 0x200);
    assert_eq!(marked(&knobs), 0, "a kit that is not live");
    knobs.host().kit.set(0x200 + SOUNDS_OFF);
    assert_eq!(marked(&knobs), 0xffff, "that kit is the live one now");
}

/// A kit record of eight sounds of the fake, which lie [`STRIDE`] apart from [`SOUNDS_OFF`] on.
fn kit_bytes() -> Vec<u8> {
    vec![0; (SOUNDS_OFF + 8 * STRIDE) as usize]
}

#[test]
fn an_undo_marks_the_tracks_whose_sound_it_changes() {
    let knobs = knobs();
    // the live kit's record
    let record = DATA + 0x100;
    let now = kit_bytes();
    kit_restored(knobs.host(), 8, record, &now, &now);
    assert_eq!(marked(&knobs), 0);
    let mut copy = kit_bytes();
    // the last byte of the sound of track 2 and the first of track 5
    copy[(SOUNDS_OFF + 3 * STRIDE - 1) as usize] = 1;
    copy[(SOUNDS_OFF + 5 * STRIDE) as usize] = 1;
    // and a byte of the kit that is of no sound
    copy[0] = 1;
    kit_restored(knobs.host(), 8, record, &now, &copy);
    assert_eq!(marked(&knobs), 1 << 2 | 1 << 5);
}

#[test]
fn a_reload_of_the_service_keeps_every_mark() {
    use dkrt_abi::provider::State;
    let core = FakeCore::new();
    let mut old = knobs();
    sound_written(old.host(), 8, SOUNDS);
    kit_written(old.host(), DATA + 0x200);
    let mut bytes = vec![0; State::<FakeCore>::export_max(&old, &core)];
    let len = old.export(&core, &mut bytes);
    // the new copy of the file has marks of its own, none
    let mut new = knobs();
    assert_eq!(new.import(&core, Some(&bytes[..len])), Ok(()));
    assert_eq!(marked(&new), 1);
    new.host().kit.set(0x200 + SOUNDS_OFF);
    assert_eq!(marked(&new), 0xffff);
}

#[test]
fn a_reader_without_a_project_is_told_so() {
    use dkrt_sdk::proto::E_SET_NO_PROJECT;
    let core = FakeCore::new();
    let knobs = knobs();
    knobs.host().project.set(0);
    sound_written(knobs.host(), 8, SOUNDS);
    let kit = knobs.host().live_kit();
    assert_eq!(knobs.replaced(&core, kit), Err(E_SET_NO_PROJECT));
    assert_eq!(knobs.take_replaced(&core, kit, 1), Err(E_SET_NO_PROJECT));
}

#[test]
fn a_loaded_or_new_project_has_no_mark_and_marks_its_own() {
    let knobs = knobs();
    sound_written(knobs.host(), 8, SOUNDS);
    knobs.host().project.set(0x99);
    assert_eq!(marked(&knobs), 0);
    sound_written(knobs.host(), 8, SOUNDS + 4);
    assert_eq!(marked(&knobs), 1 << 1);
}
