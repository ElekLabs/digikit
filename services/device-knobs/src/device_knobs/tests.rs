use super::*;
use crate::fake::{FakeHost, FACTS};
use dkrt_abi::parameter::PARAMETER_CHOICE;
use dkrt_test_support::FakeCore;

/// A core whose track 0 has machine 2; no other track is there.
fn core() -> FakeCore {
    let core = FakeCore::new();
    core.track_types.borrow_mut().insert(0, 2);
    core
}

fn knobs() -> DeviceKnobs<FakeHost> {
    DeviceKnobs::new(FakeHost::new(), FACTS)
}

/// The item number of a knob of the made-up firmware.
fn item(owner: u8, place: u8) -> u32 {
    let rows = FakeHost::new().rows;
    let at = |row: &&StockRow| (row[0], row[1]) == (u32::from(owner), u32::from(place));
    Knob::new(owner, place).item(rows.iter().find(at).unwrap_or(&[0; 13]))
}

fn at(
    knobs: &mut DeviceKnobs<FakeHost>,
    core: &FakeCore,
    item: u32,
    track: Option<u32>,
) -> Result<(u32, ParameterInfo), Status> {
    let mut info = ParameterInfo::EMPTY;
    let code = DeviceKnobStore::knob(knobs, core, item, track.map(Track), &mut info)?;
    Ok((code.0, info))
}

#[test]
fn a_knob_has_the_code_names_and_range_of_its_row() {
    let (code, info) = at(&mut knobs(), &core(), item(2, 25), Some(0)).unwrap();
    assert_eq!(code, 1);
    assert_eq!(&info.label[..9], b"Src Tune\0");
    assert_eq!(&info.short_label[..5], b"TUNE\0");
    assert_eq!(
        (info.range.min, info.range.max, info.range.def),
        (0, 0x7f00, 0x4000)
    );
    assert_eq!(info.scope, SCOPE_TRACK);
}

#[test]
fn a_knob_that_the_firmware_steps_is_told_as_a_choice() {
    let (core, mut knobs) = (core(), knobs());
    let flags = |knobs: &mut _, item| at(knobs, &core, item, None).map(|k| k.1.flags);
    assert_eq!(flags(&mut knobs, item(2, 25)), Ok(0));
    assert_eq!(flags(&mut knobs, item(3, 40)), Ok(PARAMETER_CHOICE));
}

#[test]
fn a_knob_that_the_track_has_not_is_not_found_and_without_a_track_it_is() {
    let (core, mut knobs) = (core(), knobs());
    assert_eq!(
        at(&mut knobs, &core, item(4, 40), Some(0)),
        Err(E_NOT_FOUND)
    );
    assert_eq!(at(&mut knobs, &core, item(4, 40), None).map(|k| k.0), Ok(3));
    knobs.host().filter.set(1);
    assert_eq!(
        at(&mut knobs, &core, item(4, 40), Some(0)).map(|k| k.0),
        Ok(3)
    );
    assert_eq!(
        at(&mut knobs, &core, item(3, 40), Some(0)),
        Err(E_NOT_FOUND)
    );
}

#[test]
fn a_track_without_a_project_and_an_unknown_item_are_refused() {
    let (core, mut knobs) = (core(), knobs());
    assert_eq!(
        at(&mut knobs, &core, item(2, 25), Some(1)),
        Err(E_SET_NO_PROJECT)
    );
    assert_eq!(at(&mut knobs, &core, item(2, 26), None), Err(E_NOT_FOUND));
    assert_eq!(at(&mut knobs, &core, 0x1_0000, None), Err(E_NOT_FOUND));
}

#[test]
fn the_knobs_are_listed_whatever_the_track() {
    let (core, mut knobs) = (core(), knobs());
    let mut all = vec![];
    let mut after = None;
    while let Ok(next) = DeviceKnobStore::next(&mut knobs, &core, after) {
        all.push(next);
        after = Some(next);
    }
    assert_eq!(all, [item(2, 25), item(3, 40), item(4, 40), item(10, 60)]);
}

#[test]
fn the_first_knob_of_a_track_is_one_that_it_has() {
    let core = core();
    core.track_types.borrow_mut().insert(1, 0);
    let mut knobs = knobs();
    assert_eq!(
        knobs.first(&core, Track(0)),
        Ok(TargetId::device(item(2, 25)))
    );
    assert_eq!(
        knobs.first(&core, Track(1)),
        Ok(TargetId::device(item(3, 40)))
    );
}

#[test]
fn the_service_starts_with_an_empty_index_and_reads_it_at_the_first_question() {
    let core = core();
    let mut slot = core::mem::MaybeUninit::<DeviceKnobs<FakeHost>>::uninit();
    assert_eq!(Provider::start_in(&core, &mut slot), Ok(()));
    // SAFETY: `start_in` wrote it
    let mut knobs = unsafe { slot.assume_init() };
    assert_eq!(
        DeviceKnobStore::next(&mut knobs, &core, None),
        Ok(item(2, 25))
    );
}

/// A later OS that numbers the rows differently: the saved name finds no knob, never another one.
#[test]
fn a_saved_knob_whose_row_is_another_knob_now_is_not_found() {
    let core = core();
    let saved = DeviceKnobStore::next(&mut knobs(), &core, None).unwrap();
    let mut host = FakeHost::new();
    // the same owner and place, another control change number
    host.rows[1][6] = 99;
    let mut later = DeviceKnobs::new(host, FACTS);
    assert_eq!(at(&mut later, &core, saved, None), Err(E_NOT_FOUND));
}
