//! The cases that reload a module.
use super::*;

/// `reload_equivalence`: the state after `A` is the state after `A`, unload `A`, `A`; what `B` alone writes is the same after `A`, unload `A`, `B` (and the capacity counts and
/// the service's view are `B`'s); the capacity counts and the service's view return to their start after the unload.
pub fn reload_equivalence<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    let start = l.snapshot();
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    let after_a = l.snapshot();
    l.unload(0);
    expect_small("after unload A", f, &start, &l.snapshot());
    assert_eq!(
        l.load(0, &f.a),
        OK,
        "{}: module A is refused after its unload",
        f.name
    );
    expect("A, unload A, A differs from A", f, &after_a, &l.snapshot());
    l.unload(0);

    let l = Lifecycle::<S>::new(f);
    assert_eq!(l.load(0, &f.b), OK, "{}: module B is refused", f.name);
    let after_b = l.snapshot();
    l.unload(0);
    assert_eq!(l.load(0, &f.a), OK);
    l.unload(0);
    assert_eq!(
        l.load(0, &f.b),
        OK,
        "{}: module B is refused after A",
        f.name
    );
    // what `A` held and released stays as the service's free values (a machine row is `A`'s by its key, whatever loads next), which `B` alone never wrote: `B`'s own
    // words, DSP state and ids are what is compared, and the capacity counts
    // (a service that parks the rows of an absent module keeps A's row, so B has the next one: B's words are in another row and are not compared)
    if f.parks_rows {
        not_applicable(
            f.name,
            "B's rows after A came and went",
            "the service parks the rows of an absent module, so B takes the next row",
        );
    } else {
        let lost = after_b.by_type(&f.rows).lost_in(
            &l.snapshot().by_type(&f.rows),
            &|a, v| (f.parked)(&l.core, a, v),
            &|o, v| (f.kept_dsp)(&l.core, o, v),
            &|o, v| (f.rows.kept)(&l.core, o, v),
        );
        assert!(
            lost.is_empty(),
            "{} ({}): A, unload A, B differs from B\n{lost}",
            f.name,
            profile(f)
        );
    }
    expect_small("A, unload A, B", f, &after_b, &l.snapshot());
    l.unload(0);
}

/// `reload_ten_times`: `reload_equivalence` ten times: no table grows and no sticky value drifts.
pub fn reload_ten_times<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    let first = l.snapshot();
    for i in 0..10 {
        l.unload(0);
        assert_eq!(
            l.load(0, &f.a),
            OK,
            "{}: module A is refused at reload {i}",
            f.name
        );
        expect(
            &std::format!("reload {i} of A drifted"),
            f,
            &first,
            &l.snapshot(),
        );
    }
    l.unload(0);
    assert_eq!(l.load(0, &f.b), OK);
    let first_b = l.snapshot();
    for i in 0..10 {
        l.unload(0);
        assert_eq!(l.load(0, &f.a), OK);
        l.unload(0);
        assert_eq!(
            l.load(0, &f.b),
            OK,
            "{}: module B is refused at round {i}",
            f.name
        );
        expect(
            &std::format!("round {i} of A and B drifted"),
            f,
            &first_b,
            &l.snapshot(),
        );
    }
    l.unload(0);
}
