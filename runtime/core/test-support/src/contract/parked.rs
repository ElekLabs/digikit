//! The cases about rows and values a service parks while a module is away.
use super::*;

/// `a_reload_that_ends_leaves_no_placeholder`: what a service parks during a reload (a placeholder for the module's numbers) is, when the reload ends, what a plain unload leaves, in both ways it can end:
/// the new version loads (it takes the placeholder over) or it does not (`live_done` keeps the placeholder of a number the service holds: the module is absent, E5d). Both
/// leave the capacity counts and the service's view as they were at the start, and the DSP state but for the bytes `kept_dsp` names (the parked rows), so a row that leaks
/// fails here. The memory words of an unload hold the placeholder values (`kept` names them where a fixture has any), and are not compared.
pub fn a_reload_that_ends_leaves_no_placeholder<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    let start = l.snapshot();
    // the new version loads: A, then the reload of A
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    l.core.live_op.set(1);
    l.unload(0);
    assert_eq!(
        l.load(0, &f.a),
        OK,
        "{}: the reload of A is refused",
        f.name
    );
    unsafe { l.driver.live_done(&l.core) };
    l.core.live_op.set(0);
    l.unload(0);
    let end = l.snapshot();
    expect_small("A, its reload, unload A", f, &start, &end);
    assert!(
        dsp_same(f, &l.core, &start, &end),
        "{} ({}): the DSP state after a reload and an unload differs from the start",
        f.name,
        profile(f)
    );
    // the new version does not load
    assert_eq!(l.load(0, &f.a), OK);
    l.core.live_op.set(1);
    l.unload(0);
    unsafe { l.driver.live_done(&l.core) };
    l.core.live_op.set(0);
    let end = l.snapshot();
    expect_small("A, a reload that fails", f, &start, &end);
    assert!(
        dsp_same(f, &l.core, &start, &end),
        "{} ({}): the DSP state after a failed reload differs from the start",
        f.name,
        profile(f)
    );
    // the module is not loaded, as after a plain unload: the firmware words are those a plain unload leaves (a machine row is MISSING in both)
    let failed = l.snapshot();
    // the second service ends here: a fixture reads the latest started one (`subject`), and the check below is of `l`
    let plain = {
        let plain = Lifecycle::<S>::new(f);
        assert_eq!(plain.load(0, &f.a), OK);
        plain.unload(0);
        plain.snapshot()
    };
    assert!(
        plain.mem == failed.mem,
        "{} ({}): the memory after a failed reload differs from a plain unload\n{}",
        f.name,
        profile(f),
        plain.diff(&failed)
    );
    l.expect_all_parked();
}

/// `a_live_unload_and_load_keeps_the_numbers`: a live unload of a module and a live load of it again (docs/plans/extension-model.md E5c) leave the service as it was: the job ends an unload with `live_done`
/// and no settle, and a load settles over the live set with the file at its index before it loads. With A and B loaded, take B down and load it again: B gets the numbers
/// it had, A is untouched, and the service holds what it held before. The same for A alone.
pub fn a_live_unload_and_load_keeps_the_numbers<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    assert_eq!(l.load(1, &f.b), OK, "{}: module B is refused", f.name);
    let both = l.snapshot();
    for round in 0..3 {
        l.unload(1);
        unsafe { l.driver.live_done(&l.core) };
        l.settle_over(&[&f.a, &f.b]);
        assert_eq!(
            l.load(1, &f.b),
            OK,
            "{}: B is refused when loaded again (round {round})",
            f.name
        );
        unsafe { l.driver.live_done(&l.core) };
        expect(
            &std::format!("unload and load of B (round {round}) changed what the service holds"),
            f,
            &both,
            &l.snapshot(),
        );
    }
    l.unload(1);
    l.unload(0);
    // A alone, numbered by a run-time settle (the snapshot after the boot's settle counts every module of the fixture)
    l.settle_over(&[&f.a]);
    assert_eq!(l.load(0, &f.a), OK);
    let alone = l.snapshot();
    l.unload(0);
    unsafe { l.driver.live_done(&l.core) };
    l.settle_over(&[&f.a]);
    assert_eq!(
        l.load(0, &f.a),
        OK,
        "{}: A is refused when loaded again",
        f.name
    );
    unsafe { l.driver.live_done(&l.core) };
    expect(
        "unload and load of A changed what the service holds",
        f,
        &alone,
        &l.snapshot(),
    );
    l.unload(0);
}

/// `a_reload_takes_over_the_parked_row_and_a_failed_one_leaves_the_gap_row`: a reload of module A (the live op set, its unload, its load) takes over what the unload parked: the load gets the same rows and the same words on the link
/// as before, and the service holds what it held with A loaded. Where the service parks DSP rows (`Fixture::parks_rows`), the words that run a row stay on while A is
/// gone; where it does not, they are off. A reload that ends without A (`live_done`) leaves the rows off, as a plain unload does.
pub fn a_reload_takes_over_the_parked_row_and_a_failed_one_leaves_the_gap_row<S: Subject>(
    f: &Fixture,
) {
    let on = |s: &Snapshot| -> Vec<bool> {
        f.enable
            .iter()
            .zip(&s.enable)
            .map(|(e, w)| *w != 0 && *w != e.2)
            .collect()
    };
    let l = Lifecycle::<S>::new(f);
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    let loaded = l.snapshot();
    if f.enable.is_empty() {
        not_applicable(
            f.name,
            "the rows of A while A is gone",
            "the fixture names no link word that runs a row (`enable`)",
        );
    } else {
        assert!(
            on(&loaded).contains(&true),
            "{}: the load of A publishes no row: the check of the parked rows sees nothing",
            f.name
        );
    }
    // the reload: A is parked, then taken over
    l.core.live_op.set(1);
    l.unload(0);
    let parked = l.snapshot();
    if f.parks_rows {
        assert_eq!(
            parked.enable,
            loaded.enable,
            "{} ({}): a parked row keeps its words on the link",
            f.name,
            profile(f)
        );
    }
    assert_eq!(
        on(&parked),
        if f.parks_rows {
            on(&loaded)
        } else {
            std::vec![false; f.enable.len()]
        },
        "{} ({}): the rows of A while A is gone (parks_rows {})",
        f.name,
        profile(f),
        f.parks_rows
    );
    assert_eq!(
        l.load(0, &f.a),
        OK,
        "{}: the reload of A is refused",
        f.name
    );
    let again = l.snapshot();
    assert_eq!(
        again.enable,
        loaded.enable,
        "{} ({}): the reload of A runs other rows or types than the first load",
        f.name,
        profile(f)
    );
    expect(
        "the reload of A changed what the service holds",
        f,
        &loaded,
        &again,
    );
    unsafe { l.driver.live_done(&l.core) };
    expect(
        "the end of a reload that took everything over changed what the service holds",
        f,
        &loaded,
        &l.snapshot(),
    );
    l.core.live_op.set(0);
    l.unload(0);
    gap_rows_after_an_unload(f, &on, &loaded, &l.snapshot());
    // a reload that ends without A: what nobody took over is freed
    assert_eq!(l.load(0, &f.a), OK);
    l.core.live_op.set(1);
    l.unload(0);
    unsafe { l.driver.live_done(&l.core) };
    l.core.live_op.set(0);
    gap_rows_after_an_unload(f, &on, &loaded, &l.snapshot());
    l.expect_all_parked();
}

/// What a module's rows are after its unload, or after a reload that ended without it (E5d: the module is absent either way): where the service parks the rows of an
/// absent module (`Fixture::parks_rows`) the words that run a row stay on, as with A loaded (the rows are disabled by other means, which the service's own tests check);
/// where it does not they are off. This is the half of `a_reload_takes_over_the_parked_row_and_a_failed_one_leaves_the_gap_row` that says what a gone module's rows are.
pub fn gap_rows_after_an_unload(
    f: &Fixture,
    on: &dyn Fn(&Snapshot) -> Vec<bool>,
    loaded: &Snapshot,
    s: &Snapshot,
) {
    if f.absent_rows.is_some() {
        let rows = on(loaded).iter().filter(|o| **o).count();
        assert_eq!(
            s.placeholder_rows(&f.rows),
            rows,
            "{} ({}): the rows of A after its unload are placeholders",
            f.name,
            profile(f)
        );
    }
    if f.parks_rows {
        assert_eq!(
            s.enable,
            loaded.enable,
            "{} ({}): the rows of an absent module do not keep their words: {:x?}",
            f.name,
            profile(f),
            s.enable
        );
    } else {
        assert!(
            on(s).iter().all(|o| !o),
            "{} ({}): a row of A still runs after its unload: {:x?}",
            f.name,
            profile(f),
            s.enable
        );
    }
}

/// `parked_values_belong_to_the_module_and_kit_that_left` (`Fixture::parked_knobs`): the values the user turned survive a reload of the same module, as the firmware's kit array keeps them, and only that: they are the defaults
/// when another kit is live at the load, when a kit load ran while the module was gone, when another module takes the row, and when a module of another name has the
/// same keys. The user's value is `0x1234`, a word no fixture holds as a default. Docs: docs/plans/extension-model.md, E5b.
pub fn parked_values_belong_to_the_module_and_kit_that_left<S: Subject>(f: &Fixture) {
    let Some(k) = f.parked_knobs else {
        not_applicable(
            f.name,
            "the values the user turned survive a reload",
            "the service keeps no knob values for a module that is gone (`parked_knobs`)",
        );
        return;
    };
    const TURNED: i32 = 0x1234;
    const LEFT: i32 = 0x2222;
    let mut l = Lifecycle::<S>::with_image(f, k.image);
    let (name, turned) = (f.name, "the value the user turned");
    (k.kit)(&l.core, 0);
    assert_eq!(l.load(0, &f.a), OK, "{name}: module A is refused");
    let default = (k.get)(&l.core);
    assert_ne!(
        default, TURNED,
        "{name}: the fixture's default must not be {TURNED:#x}"
    );
    (k.set)(&l.core, TURNED);
    // a reload: the job sets the live op, the teardown runs, the file loads again
    l.core.live_op.set(1);
    assert_eq!(
        unsafe { l.driver.teardown_refusal(&l.core, 1) },
        OK,
        "{name}: a loaded module is refused its teardown"
    );
    l.unload(0);
    l.core.live_op.set(0);
    assert_eq!(l.load(0, &f.a), OK, "{name}: the reload of A is refused");
    assert_eq!(
        (k.get)(&l.core),
        TURNED,
        "{name}: {turned} is lost in a reload of the same module"
    );
    // an unload and a load, with another kit live in between: the defaults
    l.unload(0);
    (k.kit)(&l.core, 1);
    assert_eq!(l.load(0, &f.a), OK);
    assert_eq!(
        (k.get)(&l.core),
        default,
        "{name}: a kit the module never held gets the defaults"
    );
    // an unload, a kit load in the firmware, then the load: the defaults
    (k.set)(&l.core, LEFT);
    l.unload(0);
    (k.kit_loaded)(&l.core);
    assert_eq!(l.load(0, &f.a), OK);
    assert_eq!(
        (k.get)(&l.core),
        default,
        "{name}: a kit was loaded while the module was gone"
    );
    // another module takes the row: its defaults, not the left value
    (k.set)(&l.core, LEFT);
    l.unload(0);
    assert_eq!(l.load(0, &f.b), OK);
    assert_ne!(
        (k.get)(&l.core),
        LEFT,
        "{name}: another module inherits the left value"
    );
    l.unload(0);
    // the same keys in a module of another name: the defaults
    (k.kit_reset)();
    (k.kit)(&l.core, 0);
    assert_eq!(l.load(0, &f.a), OK);
    (k.set)(&l.core, TURNED);
    l.unload(0);
    let own = core::mem::replace(&mut l.core.name, String::from("other\0"));
    assert_eq!(l.load(0, &f.a), OK);
    assert_eq!(
        (k.get)(&l.core),
        default,
        "{name}: a module of another name inherits the values"
    );
    l.unload(0);
    l.core.name = own;
    (k.kit_reset)();
}

/// Whether the DSP state bytes and the row tables of `end` are those of `start`, but for the bytes the fixture's `kept_dsp` and `rows.kept` name.
pub fn dsp_same(f: &Fixture, core: &FakeCore, start: &Snapshot, end: &Snapshot) -> bool {
    (0..start.dsp.len()).all(|i| start.dsp[i] == end.dsp[i] || (f.kept_dsp)(core, i, end.dsp[i]))
        && (0..start.rows.len())
            .all(|i| start.rows[i] == end.rows[i] || (f.rows.kept)(core, i, end.rows[i]))
}
