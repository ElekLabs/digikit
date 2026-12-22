//! The cases about the record kinds of the service.
use super::*;

/// `declares_its_kinds`: `declare` gives exactly the kinds `[records.kinds]` assigns to the service.
pub fn declares_its_kinds<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    assert!(
        l.declared().matches_kinds(f.kinds),
        "{}: declare gives other kinds than [records.kinds]",
        f.name
    );
}

/// The records of kind `kind` in section `sec` (a module's committed block after its 16-byte header): their bodies, in file order. A record shorter than its 8-byte header, or
/// past the end of the section, is a defect of the section and fails the case instead of looping.
pub fn bodies_of(sec: &[u8], kind: u32) -> Vec<&[u8]> {
    let mut bodies: Vec<&[u8]> = Vec::new();
    let mut at = RecordSink::HEADER;
    while at + 8 <= sec.len() {
        let word = |o: usize| u32::from_be_bytes(sec[o..o + 4].try_into().unwrap());
        // the head of a record: the service hash, then the local kind and the length as two 16-bit halves
        let len = (word(at + 4) & 0xffff) as usize;
        assert!(
            len >= 8 && at + len <= sec.len(),
            "the section has a record of length {len} at {at}"
        );
        if word(at + 4) >> 16 == kind {
            bodies.push(&sec[at + 8..at + len]);
        }
        at += len;
    }
    bodies
}

/// `validates_its_fixtures_records`: `validate_records` accepts the records the fixture's modules produce. The section a module commits is split by record kind, and each kind the service
/// owns goes through the validator as a set, as `patchkit-tools records --problems` does for a built module. A service that owns kinds must see records of at least one of them in
/// each module (else the case proves nothing). A service with rules (`Fixture::rules`) refuses at least one kind when its first record's body is one byte short.
pub fn validates_its_fixtures_records<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    for (what, m, rec) in [("A", &f.a, 0), ("B", &f.b, 1)] {
        let sec = l
            .load_staged(rec, m)
            .unwrap_or_else(|e| panic!("{}: module {what} is refused with {e}", f.name));
        let mut with_records = 0;
        let mut refused = 0;
        for &(kind, _) in f.kinds {
            let bodies = bodies_of(&sec, kind);
            if bodies.is_empty() {
                continue;
            }
            with_records += 1;
            let mut problems = Vec::new();
            l.driver
                .validate_records(kind, &bodies, &mut |p| problems.push(p.to_string()));
            assert!(
                problems.is_empty(),
                "{}: module {what}: validate_records refuses the records the module commits: {problems:?}",
                f.name
            );
            if f.rules {
                let mut short = bodies.clone();
                short[0] = &short[0][..short[0].len() - 1];
                l.driver
                    .validate_records(kind, &short, &mut |_| refused += 1);
            }
        }
        if f.rules {
            assert!(
                refused > 0,
                "{}: module {what}: validate_records accepts every kind with its first record one byte short",
                f.name
            );
        } else {
            not_applicable(
                f.name,
                "validate_records refuses a short record",
                "the service has no rule of its own (`rules`)",
            );
        }
        assert!(
            f.kinds.is_empty() || with_records > 0,
            "{}: module {what} commits no record of the kinds the service owns, so validate_records saw none",
            f.name
        );
    }
}

/// `check_writes_nothing`: `check` writes nothing. The registry check inside the load of each module runs in the state the loader checks in (after the commit, before the apply);
/// the state before and after it is the same, it makes no core call, and it goes through every step (the module loads). A second run over the section of a module
/// that is loaded is compared the same way (it may refuse there, as the module's ids are taken).
pub fn check_writes_nothing<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    for (what, m, rec) in [("A", &f.a, 0), ("B", &f.b, 1)] {
        let sec = l
            .load_staged(rec, m)
            .unwrap_or_else(|e| panic!("{}: module {what} is refused with {e}", f.name));
        if sec.len() > RecordSink::HEADER {
            let run = l
                .check_run
                .borrow_mut()
                .take()
                .expect("a section is checked");
            assert_eq!(run.result, OK, "{}: module {what}: check", f.name);
            assert_eq!(
                run.calls, 0,
                "{}: check made core calls (module {what})",
                f.name
            );
            expect(
                &std::format!("check wrote to the core (during the load of {what})"),
                f,
                &run.before,
                &run.after,
            );
        }
        let before = l.snapshot();
        let calls_before = l.core.calls().len();
        let _ = l.check_only(&sec);
        expect(
            &std::format!("check wrote to the core (module {what} loaded)"),
            f,
            &before,
            &l.snapshot(),
        );
        assert_eq!(
            l.core.calls().len(),
            calls_before,
            "{}: check made calls (module {what} loaded)",
            f.name
        );
    }
    l.unload(0);
    l.unload(1);
}
