use super::*;

const A: u32 = 4;
const B: u32 = 9;
const T: u32 = 0x31;
const U: u32 = 0x77;

fn known(slot: u32, stamp: u32) -> Option<Pair> {
    Some(Pair::new(slot, stamp))
}

/// The table: what a recorded pair means for the image that belongs to `known`.
#[test]
fn a_recorded_pair_against_the_pair_the_image_belongs_to() {
    let p = Pair::new;
    let cases = [
        // (known, recorded, change)
        ("the same pair", known(A, T), p(A, T), Change::Nothing),
        (
            "a load of the open project",
            known(A, T),
            p(A, U),
            Change::Loaded(p(A, U)),
        ),
        (
            "a load of another project",
            known(A, T),
            p(B, U),
            Change::Loaded(p(B, U)),
        ),
        ("a save-as", known(A, T), p(B, T), Change::SavedAs(p(B, T))),
        (
            "a New project",
            known(A, T),
            p(NO_SLOT, U),
            Change::Left(p(NO_SLOT, U)),
        ),
        (
            "the setter's -1",
            known(A, T),
            p(NO_SLOT, T),
            Change::Left(p(NO_SLOT, T)),
        ),
        (
            "a slot past 127 is none",
            known(A, T),
            p(200, T),
            Change::Left(p(NO_SLOT, T)),
        ),
        (
            "the first save of a project in no slot",
            known(NO_SLOT, U),
            p(A, U),
            Change::SavedAs(p(A, U)),
        ),
        (
            "a load from a project in no slot",
            known(NO_SLOT, U),
            p(A, T),
            Change::Loaded(p(A, T)),
        ),
        (
            "none again",
            known(NO_SLOT, U),
            p(NO_SLOT, U),
            Change::Nothing,
        ),
        (
            "the first pair, a slot",
            None,
            p(A, T),
            Change::Loaded(p(A, T)),
        ),
        (
            "the first pair, no slot",
            None,
            p(NO_SLOT, T),
            Change::Nothing,
        ),
    ];
    for (what, known, recorded, expected) in cases {
        assert_eq!(compare(known, recorded), expected, "{what}");
    }
}

#[test]
fn a_repeat_of_a_recorded_pair_is_nothing_and_a_start_read_ends_with_the_first_pair() {
    let mut open = OpenProject::new();
    open.wait_for_start_pair();
    assert!(open.wants_start_pair());
    let (change, before) = open.recorded(Pair::new(A, T));
    assert_eq!((change, before), (Change::Loaded(Pair::new(A, T)), None));
    assert!(!open.wants_start_pair());
    assert_eq!(open.recorded(Pair::new(A, T)).0, Change::Nothing);
    // a save-as is known from then on
    assert_eq!(
        open.recorded(Pair::new(B, T)).0,
        Change::SavedAs(Pair::new(B, T))
    );
    assert_eq!(open.recorded(Pair::new(B, T)).0, Change::Nothing);
    assert_eq!(open.known(), Some(Pair::new(B, T)));
}

#[test]
fn a_start_in_no_slot_knows_the_live_stamp_for_the_first_save() {
    let mut open = OpenProject::new();
    open.wait_for_start_pair();
    assert_eq!(open.start_pair(Pair::new(NO_SLOT, T)), Change::Nothing);
    assert!(!open.wants_start_pair());
    assert_eq!(
        open.recorded(Pair::new(A, T)).0,
        Change::SavedAs(Pair::new(A, T))
    );
}

#[test]
fn a_load_takes_the_stamp_of_the_last_save_until_the_slots_record_shows_it() {
    let mut open = OpenProject::new();
    assert_eq!(open.load_stamp(A, T), T, "no save: the record's stamp");
    open.save_recorded(Pair::new(A, U));
    assert_eq!(open.load_stamp(B, T), T, "another slot");
    assert_eq!(open.load_stamp(A, T), U, "the record lags");
    assert_eq!(open.load_stamp(A, T), U, "asked again");
    assert_eq!(open.load_stamp(A, U), U, "the record shows it");
    assert_eq!(open.load_stamp(A, T), T, "and the save is forgotten");
}

#[test]
fn a_clear_or_a_paste_of_the_slot_forgets_its_save() {
    let mut open = OpenProject::new();
    open.save_recorded(Pair::new(A, U));
    let mut bits = [0u8; 16];
    bits[(B / 8) as usize] = 1 << (B % 8);
    open.slots_changed(&bits);
    assert_eq!(open.load_stamp(A, T), U);
    bits[(A / 8) as usize] |= 1 << (A % 8);
    open.slots_changed(&bits);
    assert_eq!(open.load_stamp(A, T), T);
}
