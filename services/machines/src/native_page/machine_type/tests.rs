use super::*;
use dkrt_abi::profiles::ST;
use dkrt_test_support::FakeCore;

/// No sound of the browser is selected: the index the firmware gives then.
const NONE_BROWSED: u32 = BROWSER_SOUNDS;

/// A page made up for both ways: the browser's selected sound, the page's track and the type of that track's sound (-1: no sound).
#[derive(Clone, Copy)]
struct Page {
    browsed: Option<(u32, i32)>,
    track: u32,
    track_type: i32,
}

impl AskedPage for Page {
    fn selected_type(&self) -> i32 {
        // the firmware makes the choice between the browser's sound and the track's itself
        self.browsed.map_or(self.track_type, |(_, ty)| ty)
    }
    fn track(&self) -> u32 {
        self.track
    }
}

impl ReadPage for Page {
    fn sound_index(&self) -> u32 {
        self.browsed.map_or(NONE_BROWSED, |(index, _)| index)
    }
    fn browser_type(&self, index: u32) -> i32 {
        let (selected, ty) = self.browsed.expect("no sound of the browser is selected");
        assert_eq!(index, selected);
        ty
    }
    fn track(&self) -> u32 {
        self.track
    }
    fn track_type(&self, track: u32) -> i32 {
        assert_eq!(track, self.track);
        self.track_type
    }
}

/// The answers of both ways for `page` on the Syntakt, whose first 8 tracks alone hold our machines.
fn both(page: Page) -> [TrackMachine; 2] {
    let core = FakeCore::on_device(ST.id);
    [Asked(page).machine(&core), Read(page).machine(&core)]
}

#[test]
fn the_browsers_sound_wins_over_the_tracks() {
    let ours = ST.dyn_type_first as i32;
    let page = Page {
        browsed: Some((BROWSER_SOUNDS - 1, ours)),
        track: 0,
        track_type: 1,
    };
    assert_eq!(both(page), [TrackMachine::Usable(ours); 2]);
}

#[test]
fn one_of_our_types_on_a_barred_track_is_barred() {
    let page = Page {
        browsed: None,
        track: 8,
        track_type: ST.dyn_type_first as i32,
    };
    assert_eq!(both(page), [TrackMachine::Barred; 2]);
}

#[test]
fn a_type_nobody_knows_is_passed_on() {
    let page = Page {
        browsed: None,
        track: 8,
        track_type: 15,
    };
    assert_eq!(both(page), [TrackMachine::Usable(15); 2]);
}

#[test]
fn without_a_sound_there_is_no_type() {
    let page = Page {
        browsed: None,
        track: 0,
        track_type: -1,
    };
    assert_eq!(both(page), [TrackMachine::Usable(-1); 2]);
}
