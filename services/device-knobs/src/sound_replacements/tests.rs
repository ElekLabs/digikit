use super::{SoundReplacements, EXPORT_MAX, KITS};

const P: u32 = 0x1111_2222;

#[test]
fn a_mark_is_of_its_tracks_of_its_kit_alone() {
    let mut r = SoundReplacements::NONE;
    r.mark(P, 0x100, 1 << 2);
    r.mark(P, 0x100, 1 << 5);
    assert_eq!(r.marked(P, 0x100), 1 << 2 | 1 << 5);
    assert_eq!(r.marked(P, 0x200), 0);
}

#[test]
fn a_taken_mark_is_gone_and_a_second_take_changes_nothing() {
    let mut r = SoundReplacements::NONE;
    r.mark(P, 0x100, 0b111);
    for _ in 0..2 {
        r.take(P, 0x100, 0b101);
        assert_eq!(r.marked(P, 0x100), 0b010);
    }
}

#[test]
fn a_mark_that_came_after_the_read_outlives_the_take() {
    let mut r = SoundReplacements::NONE;
    r.mark(P, 0x100, 0b01);
    let read = r.marked(P, 0x100);
    r.mark(P, 0x100, 0b10);
    r.take(P, 0x100, read);
    assert_eq!(r.marked(P, 0x100), 0b10);
}

#[test]
fn another_project_has_no_mark() {
    let mut r = SoundReplacements::NONE;
    r.mark(P, 0x100, 1);
    assert_eq!(r.marked(P + 1, 0x100), 0, "loaded or new");
    r.take(P + 1, 0x100, 1);
    assert_eq!(r.marked(P, 0x100), 1, "a take of another project");
    r.mark(P + 1, 0x200, 1);
    assert_eq!((r.marked(P + 1, 0x100), r.marked(P + 1, 0x200)), (0, 1));
    assert_eq!(r.marked(P, 0x100), 0, "the earlier project is gone");
}

#[test]
fn nothing_is_marked_without_a_project() {
    let mut r = SoundReplacements::NONE;
    r.mark(0, 0x100, 1);
    r.mark(P, 0, 1);
    assert_eq!((r.marked(0, 0x100), r.marked(P, 0)), (0, 0));
}

#[test]
fn every_kit_of_a_project_and_the_temporary_one_keeps_its_mark() {
    let mut r = SoundReplacements::NONE;
    for kit in 1..=KITS as u32 {
        r.mark(P, kit, 1 << 7);
    }
    assert!((1..=KITS as u32).all(|kit| r.marked(P, kit) == 1 << 7));
    // a taken kit gives its place to another one
    r.take(P, 3, 1 << 7);
    r.mark(P, KITS as u32 + 1, 1);
    assert_eq!(r.marked(P, KITS as u32 + 1), 1);
}

#[test]
fn a_new_copy_of_the_service_has_the_marks_of_the_old_one() {
    let mut old = SoundReplacements::NONE;
    old.mark(P, 0x0102_0304, 0xffff);
    old.mark(P, 0x500, 1 << 9);
    let mut bytes = [0; EXPORT_MAX];
    let len = old.export(&mut bytes);
    let mut new = SoundReplacements::NONE;
    new.import(&bytes[..len]);
    for kit in [0x0102_0304, 0x500, 0x600] {
        assert_eq!(new.marked(P, kit), old.marked(P, kit), "{kit:#x}");
    }
}
