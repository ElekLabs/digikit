use super::{SoundReplacements, EXPORT_MAX, KITS};

#[test]
fn a_replacement_counts_for_its_track_of_its_kit_alone() {
    let mut r = SoundReplacements::NONE;
    r.replaced(0x100, 2);
    r.replaced(0x100, 2);
    assert_eq!(r.count(0x100, 2), 2);
    assert_eq!((r.count(0x100, 3), r.count(0x200, 2)), (0, 0));
}

#[test]
fn another_kit_is_another_sound_on_every_track() {
    let mut r = SoundReplacements::NONE;
    r.replaced(0x100, 0);
    r.kit_replaced(0x100);
    assert_eq!((r.count(0x100, 0), r.count(0x100, 15)), (2, 1));
    assert_eq!(r.count(0x200, 0), 0);
}

#[test]
fn a_write_outside_the_kits_and_tracks_counts_nothing() {
    let mut r = SoundReplacements::NONE;
    r.replaced(0, 1);
    r.replaced(0x100, 16);
    assert_eq!((r.count(0, 1), r.count(0x100, 16)), (0, 0));
}

#[test]
fn every_kit_of_a_project_and_the_temporary_one_keeps_its_count() {
    let mut r = SoundReplacements::NONE;
    for kit in 1..=KITS as u32 {
        r.replaced(kit, 7);
    }
    assert!((1..=KITS as u32).all(|kit| r.count(kit, 7) == 1));
}

#[test]
fn a_new_copy_of_the_service_has_the_numbers_of_the_old_one() {
    let mut old = SoundReplacements::NONE;
    old.kit_replaced(0x0102_0304);
    old.replaced(0x500, 9);
    let mut bytes = [0; EXPORT_MAX];
    let len = old.export(&mut bytes);
    let mut new = SoundReplacements::NONE;
    new.import(&bytes[..len]);
    for (kit, track) in [(0x0102_0304, 0), (0x500, 9), (0x500, 8), (0x600, 0)] {
        assert_eq!(
            new.count(kit, track),
            old.count(kit, track),
            "{kit:#x} {track}"
        );
    }
}
