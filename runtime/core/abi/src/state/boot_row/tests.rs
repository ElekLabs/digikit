use super::*;
use crate::plan::Reason;

fn accepted() -> BootRow {
    let mut r = BootRow::SELECTED;
    assert!(r.planned(Verdict::Accepted));
    r
}

#[test]
fn an_accepted_module_goes_planned_init_active() {
    let mut r = BootRow::SELECTED;
    assert!(r.planned(Verdict::Accepted));
    assert_eq!(r.state(), STATE_PLANNED);
    assert!(r.init());
    assert_eq!(r.state(), STATE_INIT);
    assert!(r.finished(OK));
    assert_eq!(r.state(), STATE_ACTIVE);
}

#[test]
fn a_module_with_a_dsp_part_goes_through_dsp_loading() {
    let mut r = accepted();
    r.init();
    assert!(r.finished(LOADING));
    assert_eq!(r.state(), STATE_DSP_LOADING);
    assert!(r.dsp_done(OK));
    assert_eq!(r.state(), STATE_ACTIVE);
    // a second DSP result does nothing
    assert!(!r.dsp_done(E_DSP_XFER));
    assert_eq!(r.state(), STATE_ACTIVE);
}

#[test]
fn a_failed_dsp_part_and_a_failed_load_are_failed() {
    let mut a = accepted();
    a.init();
    a.finished(E_INIT);
    assert_eq!(a.state(), STATE_FAILED);
    let mut b = accepted();
    b.init();
    b.finished(LOADING);
    assert!(b.dsp_done(E_DSP_ROWS));
    assert_eq!(b.state(), STATE_FAILED);
}

#[test]
fn a_refused_module_keeps_its_detail_and_never_starts() {
    let cases = [
        (Reason::NeedMissing(0x5eed), [0x5eed, 0]),
        (Reason::NeedVersion, [0, 0]),
        (Reason::UnownedKind(0x5e7, 90), [0x5e7, 90]),
        (Reason::Short(0x5e7, 0xb001), [0x5e7, 0xb001]),
        (Reason::DuplicateKey(5, 0x1234), [5, 0x1234]),
    ];
    for (why, detail) in cases {
        let mut r = BootRow::SELECTED;
        assert!(r.planned(Verdict::Refused(why)));
        assert_eq!(r.state(), STATE_REFUSED, "{why:?}");
        assert_eq!(r.detail(), detail, "{why:?}");
        assert!(!r.init(), "a refused module does not start");
        assert!(!r.finished(OK), "and cannot become active");
        assert_eq!(r.state(), STATE_REFUSED);
    }
}

#[test]
fn a_transition_from_the_wrong_state_does_nothing() {
    let mut r = BootRow::SELECTED;
    assert!(!r.init(), "SELECTED is not PLANNED");
    assert!(!r.finished(OK));
    assert!(!r.dsp_done(OK));
    r.planned(Verdict::Accepted);
    assert!(
        !r.planned(Verdict::Refused(Reason::NeedVersion)),
        "a planned module cannot be refused later"
    );
    assert_eq!(r.state(), STATE_PLANNED);
}

#[test]
fn safe_mode_skips_a_selected_module_and_only_that() {
    let mut r = BootRow::SELECTED;
    assert!(r.skipped());
    assert_eq!(r.state(), STATE_SKIPPED);
    assert!(!r.skipped());
    let mut a = accepted();
    assert!(!a.skipped());
}

#[test]
fn a_module_taken_down_after_its_load_is_failed_once() {
    let mut r = accepted();
    r.init();
    r.finished(OK);
    assert!(r.taken_down());
    assert_eq!(r.state(), STATE_FAILED);
    assert!(!r.taken_down(), "a second take-down is not a change");
    let mut d = accepted();
    d.init();
    d.finished(LOADING);
    assert!(d.taken_down());
    assert_eq!(d.state(), STATE_FAILED);
}

#[test]
fn a_live_load_ends_in_the_state_of_its_status_whatever_the_row_was() {
    let mut r = BootRow::SELECTED;
    r.restart();
    assert_eq!((r.state(), r.result()), (STATE_INIT, OK));
    let mut missing = [0u8; NEEDS_LEN];
    missing[..8].copy_from_slice(b"usb-bulk");
    r.loaded(E_IMPORT, &missing);
    assert_eq!(
        (r.state(), r.result(), r.needs()),
        (STATE_FAILED, E_IMPORT, &missing)
    );
    // the missing name belongs to an import error only
    r.loaded(E_INIT, &missing);
    assert_eq!((r.state(), r.needs()), (STATE_FAILED, &[0; NEEDS_LEN]));
    r.loaded(OK, &missing);
    assert_eq!((r.state(), r.result()), (STATE_ACTIVE, OK));
    r.loaded(LOADING, &missing);
    assert_eq!(r.state(), STATE_DSP_LOADING);
}

#[test]
fn a_restart_keeps_the_name_and_the_path_hash_and_drops_the_last_attempt() {
    let mut r = accepted();
    r.set_name(b"a.dkm");
    r.set_boot_path(0xfeed);
    r.set_result(E_INIT);
    r.set_needs(&[7; NEEDS_LEN]);
    r.restart();
    assert_eq!(
        (r.state(), r.result(), r.needs()),
        (STATE_INIT, OK, &[0; NEEDS_LEN])
    );
    assert_eq!((&r.name()[..6], r.boot_path()), (&b"a.dkm\0"[..], 0xfeed));
}

#[test]
fn an_unload_takes_an_active_module_to_unloaded_and_nothing_else() {
    let mut r = accepted();
    r.init();
    r.finished(OK);
    r.set_name(b"pluck.dkm");
    r.set_boot_path(0xabcd);
    assert!(r.unloaded());
    assert_eq!((r.state(), r.result()), (STATE_UNLOADED, OK));
    assert_eq!(
        (&r.name()[..10], r.boot_path()),
        (&b"pluck.dkm\0"[..], 0xabcd)
    );
    assert!(!r.unloaded());
    // a failed or still loading module stays as it is
    let mut failed = accepted();
    failed.init();
    failed.finished(E_INIT);
    let mut loading = accepted();
    loading.init();
    loading.finished(LOADING);
    let mut init = accepted();
    init.init();
    for row in [failed, loading, init] {
        let mut x = row;
        assert!(!x.unloaded());
        assert_eq!(x, row);
    }
}

#[test]
fn a_take_down_after_an_unload_still_says_failed() {
    let mut r = accepted();
    r.init();
    r.finished(OK);
    r.unloaded();
    assert!(
        r.taken_down(),
        "the manager unloaded it, then the boot record is told why"
    );
    assert_eq!(r.state(), STATE_FAILED);
}

#[test]
fn a_name_is_cut_to_the_field_with_its_nul_kept() {
    let mut r = BootRow::SELECTED;
    r.set_name(&[b'n'; 40]);
    assert_eq!(r.name()[..NAME_LEN - 1], [b'n'; NAME_LEN - 1]);
    assert_eq!(r.name()[NAME_LEN - 1], 0);
}

#[test]
fn the_leaf_of_a_path_is_the_part_after_the_last_slash() {
    assert_eq!(leaf_of(b"mods/deep/a.dkm\0junk"), b"a.dkm");
    assert_eq!(leaf_of(b"a.dkm"), b"a.dkm");
    assert_eq!(leaf_of(b"dir/\0"), b"");
}

#[test]
fn a_held_module_says_restart_needed_until_it_is_gone() {
    let mut row = accepted();
    row.init();
    row.loaded(E_DSP_XFER, &[0; NEEDS_LEN]);
    row.held();
    assert_eq!(
        (row.state(), row.result()),
        (STATE_FAILED, E_RELOAD_RETAINED)
    );
    row.released();
    assert_eq!((row.state(), row.result()), (STATE_UNLOADED, OK));
    // a row that never said it keeps its own failure
    let mut row = accepted();
    row.init();
    row.loaded(E_DSP_XFER, &[0; NEEDS_LEN]);
    row.released();
    assert_eq!((row.state(), row.result()), (STATE_FAILED, E_DSP_XFER));
}
