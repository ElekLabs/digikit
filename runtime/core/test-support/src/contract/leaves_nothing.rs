//! The cases that a module that leaves takes everything with it, and its neighbour is untouched.
use super::*;

pub fn expect_small(what: &str, f: &Fixture, a: &Snapshot, b: &Snapshot) {
    if a.small() != b.small() {
        panic!(
            "{} ({}): {what}: the table pools or the service's view are not back at their start\n  pools {:?} -> {:?}\n  state {:x?} -> {:x?}",
            f.name,
            profile(f),
            a.pools,
            b.pools,
            a.state,
            b.state
        );
    }
}

/// `another_module_is_untouched`: with `A` and `B` loaded, `A`'s unload leaves `B` as it was. What `B` alone wrote (its rows, DSP rows and ids) is still there after `B`, `A`, unload `A`
/// (rows that `A` held and cleared may hold the service's free values, which `B` alone leaves at 0); another cycle of `A` changes nothing; and `A`, `B`, unload `A`,
/// unload `B` is the start for the capacity counts and the service's view.
pub fn another_module_is_untouched<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    let start = l.snapshot();
    assert_eq!(l.load(1, &f.b), OK, "{}: module B is refused", f.name);
    // what B wrote: the words that are not the start's (a service's free rows are the start state, and may not be zero)
    let b_alone = l.snapshot().without_start(&start);
    assert_eq!(
        l.load(0, &f.a),
        OK,
        "{}: module A is refused beside B",
        f.name
    );
    l.unload(0);
    let lost = b_alone.lost_in(
        &l.snapshot(),
        &|a, v| (f.kept)(&l.core, a, v),
        &|o, v| (f.kept_dsp)(&l.core, o, v),
        &|o, v| (f.rows.kept)(&l.core, o, v),
    );
    assert!(
        lost.is_empty(),
        "{} ({}): A's unload changed what B holds\n{lost}",
        f.name,
        profile(f)
    );
    let once = l.snapshot();
    assert_eq!(
        l.load(0, &f.a),
        OK,
        "{}: module A is refused beside B again",
        f.name
    );
    l.unload(0);
    expect(
        "a second cycle of A beside B differs from the first",
        f,
        &once,
        &l.snapshot(),
    );
    l.unload(1);

    let l = Lifecycle::<S>::new(f);
    let start = l.snapshot();
    assert_eq!(l.load(0, &f.a), OK);
    assert_eq!(
        l.load(1, &f.b),
        OK,
        "{}: module B is refused beside A",
        f.name
    );
    l.unload(0);
    l.unload(1);
    expect_small("A, B, unload A, unload B", f, &start, &l.snapshot());
}

/// `leaves_no_residue`: an unload leaves nothing of the module. The state after "load `A`, unload `A`" (memory words, DSP state, the link's queue and the words that turn the
/// rows off, settings, capacity counts, the service's view) is the same as after "load `a2`, unload `a2`", both from a fresh start: `a2` has the keys of `A` and
/// other content, so whatever a release leaves of a module's content differs between the two. And no memory word that `A`'s load wrote is still at `A`'s value after
/// the unload unless the unload wrote it (its free value) or the fixture names it.
pub fn leaves_no_residue<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    let start = l.snapshot();
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    if let Some(live) = f.live {
        live(&l.core);
    }
    let loaded_a = l.snapshot();
    l.unload(0);
    let end_a = l.snapshot();
    expect_small("after unload A", f, &start, &end_a);
    // the rows that the module's load published are off after its unload (a row that was never published has no word)
    let on = |s: &Snapshot| {
        f.enable
            .iter()
            .zip(&s.enable)
            .filter(|(e, w)| **w != 0 && **w != e.2)
            .count()
    };
    assert!(
        f.absent_rows.is_none() || end_a.placeholder_rows(&f.rows) == on(&loaded_a),
        "{} ({}): the rows of A after its unload are not parked",
        f.name,
        profile(f)
    );
    // a service that parks the rows of an absent module (`parks_rows`) leaves A's row words on the link as they were: the row is parked, disabled by other means
    assert_eq!(
        on(&end_a),
        if f.parks_rows { on(&loaded_a) } else { 0 },
        "{} ({}): the rows of A after its unload (parks_rows {}): {:x?}",
        f.name,
        profile(f),
        f.parks_rows,
        end_a.enable
    );
    if f.live.is_some() {
        assert!(
            loaded_a.live != start.live,
            "{}: the live hook queues no value: the check of the link queue sees nothing",
            f.name
        );
    } else {
        not_applicable(
            f.name,
            "values left on the link queue after an unload",
            "the fixture queues no live value (`live`)",
        );
    }
    if f.enable.is_empty() {
        not_applicable(
            f.name,
            "the words that turn a row off",
            "the fixture names no link word that runs a row (`enable`)",
        );
    } else {
        assert!(
            on(&loaded_a) > 0,
            "{}: the load of A publishes no row: the check of the words that turn a row off sees nothing",
            f.name
        );
    }
    // nothing of the module is queued on the link after its unload
    assert!(
        end_a.live == start.live && end_a.reqs == start.reqs,
        "{} ({}): the unload of A leaves values or requests on the link queue: live {:x?}, {} requests",
        f.name,
        profile(f),
        end_a.live,
        end_a.reqs
    );
    let left = loaded_a.survivors(
        &start,
        &end_a,
        &|a, v| (f.kept)(&l.core, a, v),
        &|o, v| (f.kept_dsp)(&l.core, o, v),
        &|o, v| (f.rows.kept)(&l.core, o, v),
    );
    assert!(
        left.is_empty(),
        "{} ({}): the unload of A left what A wrote\n{left}",
        f.name,
        profile(f)
    );

    let l = Lifecycle::<S>::new(f);
    let fresh = l.snapshot();
    assert!(
        fresh == start,
        "{}: a fresh start differs in {:?}\n{}",
        f.name,
        fresh.differing_areas(&start),
        fresh.mem_diff(&start)
    );
    assert_eq!(l.load(0, &f.a2), OK, "{}: module a2 is refused", f.name);
    if let Some(live) = f.live {
        live(&l.core);
    }
    let loaded_a2 = l.snapshot();
    // a fixture that names every area as equal keeps nothing a module could leave behind (a service with no state of its own): there is no leftover to see
    let stateless = excuses_equal_loads(f.stateless, f.salt_same);
    if stateless {
        not_applicable(f.name, "loaded A and a2 differ", "the service has no state of its own, and no module can differ from another of the same keys");
    }
    assert!(
        stateless
            || loaded_a.same_after_unload(&loaded_a2, true).is_err()
            || loaded_a.survives.0 != loaded_a2.survives.0,
        "{}: a2 loads to the same state as A: the comparison cannot see a leftover",
        f.name
    );
    // each area has its own salt: an area where A and a2 are equal cannot show a leftover of its content
    let differ = loaded_a.differing_areas(&loaded_a2);
    let wrong: Vec<String> = ["memory", "dsp", "settings", "state", "survives"]
        .iter()
        .filter(|area| **area != "survives" || f.survives.is_some())
        .filter_map(|area| {
            let allowed = f.salt_same.iter().any(|(a, _)| a == area);
            (differ.contains(area) == allowed).then(|| {
                std::format!(
                    "{area}: loaded A and a2 {} (salt_same {})",
                    if allowed { "differ" } else { "are equal" },
                    if allowed {
                        "lists it"
                    } else {
                        "does not list it"
                    }
                )
            })
        })
        .collect();
    assert!(wrong.is_empty(), "{} ({}): {wrong:?}", f.name, profile(f));
    l.unload(0);
    let end_a2 = l.snapshot();
    let left = loaded_a2.survivors(
        &start,
        &end_a2,
        &|a, v| (f.kept)(&l.core, a, v),
        &|o, v| (f.kept_dsp)(&l.core, o, v),
        &|o, v| (f.rows.kept)(&l.core, o, v),
    );
    assert!(
        left.is_empty(),
        "{} ({}): the unload of a2 left what a2 wrote\n{left}",
        f.name,
        profile(f)
    );
    // a value the service leaves on purpose may be the module's own
    let without_kept = |s: &Snapshot| {
        s.without_kept(&start, &|a, v| (f.kept)(&l.core, a, v), &|o, v| {
            (f.rows.kept)(&l.core, o, v)
        })
    };
    if let Err(d) = without_kept(&end_a).same_after_unload(&without_kept(&end_a2), true) {
        panic!(
            "{} ({}): what A leaves after its unload differs from what a2 leaves\n{d}",
            f.name,
            profile(f)
        );
    }
}
