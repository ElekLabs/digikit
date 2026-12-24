use super::*;
use dkrt_test_support::{FakeFw, FwCall};

// rows: 0 and 1 belong to module 2 (words 0, 1), row 2 to module 3, row 3 is free, row 4 is module 2's word 2
const OWNERS: [u8; 6] = [2, 2, 3, 0, 2, 0];
const CTX: Option<Ctx> = Some(Ctx {
    view: 0x1000,
    track: 4,
    owner: 2,
});
const FIRST: u32 = 100;

#[test]
fn a_word_is_the_nth_row_of_the_owner() {
    assert_eq!(row_of_word(&OWNERS, 2, 0), Some(0));
    assert_eq!(row_of_word(&OWNERS, 2, 1), Some(1));
    assert_eq!(row_of_word(&OWNERS, 2, 2), Some(4));
    assert_eq!(row_of_word(&OWNERS, 2, 3), None);
    assert_eq!(row_of_word(&OWNERS, 3, 0), Some(2));
    assert_eq!(row_of_word(&OWNERS, 0, 0), None, "free rows have no owner");
}

#[test]
fn the_flow_of_a_click_ends_with_the_next_input_of_the_page() {
    let mut h = Held::new();
    let f = FakeFw::default();
    assert_eq!(
        get(&f, h.ctx(), &OWNERS, FIRST, 16, 4, 0),
        E_STATE,
        "no click yet"
    );
    h.begin(CTX.unwrap());
    // the callback has returned and a list is open: the flow is still ours
    assert_eq!(set(&f, h.ctx(), &OWNERS, FIRST, 16, (4, 0), 0x100), 0);
    h.input();
    assert_eq!(
        set(&f, h.ctx(), &OWNERS, FIRST, 16, (4, 0), 0x100),
        E_STATE,
        "the page got a key"
    );
    assert_eq!(get(&f, h.ctx(), &OWNERS, FIRST, 16, 4, 0), E_STATE);
    // a second click starts again
    h.begin(Ctx {
        track: 7,
        ..CTX.unwrap()
    });
    assert_eq!(get(&f, h.ctx(), &OWNERS, FIRST, 16, 7, 0), 0x0500);
}

#[test]
fn get_and_set_refuse_outside_a_callback() {
    let f = FakeFw::default();
    assert_eq!(get(&f, None, &OWNERS, FIRST, 16, 4, 0), E_STATE);
    assert_eq!(set(&f, None, &OWNERS, FIRST, 16, (4, 0), 0x100), E_STATE);
    assert!(f.calls().is_empty());
}

#[test]
fn a_foreign_word_or_a_bad_track_is_refused_without_a_call() {
    let f = FakeFw::default();
    assert_eq!(
        get(&f, CTX, &OWNERS, FIRST, 16, 4, 3),
        E_ARG,
        "module 2 has three words"
    );
    assert_eq!(set(&f, CTX, &OWNERS, FIRST, 16, (4, 9), 0), E_ARG);
    assert_eq!(get(&f, CTX, &OWNERS, FIRST, 16, 16, 0), E_ARG);
    assert_eq!(set(&f, CTX, &OWNERS, FIRST, 16, (99, 0), 0), E_ARG);
    let other = Some(Ctx {
        owner: 7,
        ..CTX.unwrap()
    });
    assert_eq!(
        get(&f, other, &OWNERS, FIRST, 16, 4, 0),
        E_ARG,
        "a module without rows"
    );
    assert!(f.calls().is_empty());
}

#[test]
fn get_of_the_page_track_uses_the_page_getter() {
    let f = FakeFw::default();
    assert_eq!(get(&f, CTX, &OWNERS, FIRST, 16, 4, 1), 0x0500);
    assert_eq!(
        f.calls(),
        [FwCall::PageValue {
            view: 0x1000,
            code: 101
        }]
    );
}

#[test]
fn get_of_another_track_reads_its_object_and_sign_extends() {
    let f = FakeFw::default();
    assert_eq!(get(&f, CTX, &OWNERS, FIRST, 16, 9, 2), -0x800);
    assert_eq!(
        f.calls(),
        [
            FwCall::Object {
                view: 0x1000,
                code: 104,
                track: 9
            },
            FwCall::ObjectValue {
                obj: 0x7000,
                code: 104
            }
        ]
    );
    let g = FakeFw {
        no_object: true,
        ..FakeFw::default()
    };
    assert_eq!(get(&g, CTX, &OWNERS, FIRST, 16, 9, 0), E_ARG);
}

#[test]
fn set_gets_the_object_of_the_view_and_calls_the_setter_with_the_code_and_track() {
    let f = FakeFw::default();
    assert_eq!(set(&f, CTX, &OWNERS, FIRST, 16, (4, 0), 5 << 8), 0);
    assert_eq!(
        f.calls(),
        [
            FwCall::Object {
                view: 0x1000,
                code: 100,
                track: 4
            },
            FwCall::Store {
                obj: 0x7000,
                code: 100,
                raw: 1280,
                track: 4
            }
        ]
    );
    let f = FakeFw::default();
    assert_eq!(set(&f, CTX, &OWNERS, FIRST, 16, (15, 2), -256), 0);
    assert_eq!(
        f.calls(),
        [
            FwCall::Object {
                view: 0x1000,
                code: 104,
                track: 15
            },
            FwCall::Store {
                obj: 0x7000,
                code: 104,
                raw: -256,
                track: 15
            }
        ]
    );
}

#[test]
fn set_refuses_while_a_mode_key_is_held_but_get_still_reads() {
    let f = FakeFw {
        held: true,
        ..FakeFw::default()
    };
    assert_eq!(set(&f, CTX, &OWNERS, FIRST, 16, (4, 0), 0x100), E_HELD);
    assert!(f.calls().is_empty(), "nothing is written");
    assert_eq!(get(&f, CTX, &OWNERS, FIRST, 16, 4, 0), 0x0500);
}

#[test]
fn set_without_an_object_writes_nothing() {
    let f = FakeFw {
        no_object: true,
        ..FakeFw::default()
    };
    assert_eq!(set(&f, CTX, &OWNERS, FIRST, 16, (4, 0), 0x100), E_ARG);
    assert!(!f.calls().iter().any(|c| matches!(c, FwCall::Store { .. })));
}

/// The last track the device can hold a machine on is served and the next one is refused with no firmware call, for get and set. Analog tracks of the Syntakt are
/// never reached.
#[test]
fn the_first_track_past_the_device_machine_tracks_is_refused_untouched() {
    for (device, tracks) in [(1, 16), (2, 16), (3, 8)] {
        assert_eq!(crate::machine_tracks::of(device), tracks, "device {device}");
        let ctx = Some(Ctx {
            track: tracks - 1,
            ..CTX.unwrap()
        });
        let ok = FakeFw::default();
        assert!(
            get(&ok, ctx, &OWNERS, FIRST, tracks, tracks - 1, 0) >= -0x8000,
            "device {device}"
        );
        assert_eq!(
            set(&ok, ctx, &OWNERS, FIRST, tracks, (tracks - 1, 0), 0x100),
            0
        );
        let f = FakeFw::default();
        assert_eq!(get(&f, ctx, &OWNERS, FIRST, tracks, tracks, 0), E_ARG);
        assert_eq!(
            set(&f, ctx, &OWNERS, FIRST, tracks, (tracks, 0), 0x100),
            E_ARG
        );
        assert!(f.calls().is_empty(), "device {device}");
    }
}

#[test]
fn a_device_without_machine_tracks_refuses_every_track() {
    assert_eq!(crate::machine_tracks::of(0), 0);
    let f = FakeFw::default();
    assert_eq!(get(&f, CTX, &OWNERS, FIRST, 0, 0, 0), E_ARG);
    assert_eq!(set(&f, CTX, &OWNERS, FIRST, 0, (0, 0), 0x100), E_ARG);
    assert!(f.calls().is_empty());
}
