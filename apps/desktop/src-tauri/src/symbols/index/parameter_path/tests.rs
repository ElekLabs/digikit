use std::collections::BTreeSet;

use super::*;
use crate::symbols::index::Processor;

fn function(entry: i64) -> FunctionRef {
    FunctionRef::unnamed(Processor::Sharc, entry)
}

fn seen(entry: i64, case: &str) -> Responder {
    Responder {
        function: function(entry),
        first_ms: None,
        cases: BTreeSet::from([case.to_string()]),
    }
}

struct Case {
    name: &'static str,
    readers: &'static [i64],
    derivers: &'static [(i64, &'static str)],
    signal: &'static [(i64, &'static str)],
    /// The page's function is 1. Then the expected steps, more, sound and tests.
    steps: &'static [(i64, Role)],
    more: usize,
    sound: bool,
    tests: usize,
}

const CASES: &[Case] = &[
    Case {
        name: "a load alone, by the function itself rather than the first reader",
        readers: &[0, 1],
        derivers: &[],
        signal: &[],
        steps: &[(1, Role::Reads)],
        more: 0,
        sound: false,
        tests: 0,
    },
    Case {
        name: "the first reader, then derivers in their order, without the reader again",
        readers: &[2],
        derivers: &[(3, "a"), (2, "b"), (1, "a")],
        signal: &[],
        steps: &[(2, Role::Reads), (3, Role::Derives), (1, Role::Derives)],
        more: 0,
        sound: false,
        tests: 1,
    },
    Case {
        name: "derivers beyond the limit are counted, the page's function is drawn",
        readers: &[],
        derivers: &[(2, "a"), (3, "a"), (4, "a"), (5, "a"), (6, "b"), (1, "c")],
        signal: &[],
        steps: &[
            (2, Role::Derives),
            (3, Role::Derives),
            (4, Role::Derives),
            (5, Role::Derives),
            (1, Role::Derives),
        ],
        more: 1,
        sound: false,
        tests: 2,
    },
    Case {
        name: "a function that only changes the signal stands last, before the sound",
        readers: &[2],
        derivers: &[],
        signal: &[(3, "a"), (1, "b")],
        steps: &[(2, Role::Reads), (1, Role::Signal)],
        more: 0,
        sound: true,
        tests: 2,
    },
    Case {
        name: "a reader that also changes the signal is not drawn twice",
        readers: &[1],
        derivers: &[],
        signal: &[(1, "a")],
        steps: &[(1, Role::Reads)],
        more: 0,
        sound: true,
        tests: 1,
    },
];

#[test]
fn draws_what_the_facts_say() {
    let observed = |list: &[(i64, &str)]| list.iter().map(|&(e, c)| seen(e, c)).collect();
    for case in CASES {
        let parameter = ParameterRef {
            id: "p".into(),
            page: "Page".into(),
            name: "Name".into(),
            scope: "track".into(),
        };
        let path = ParameterPath::through(
            Some(1),
            parameter,
            Facts {
                readers: case.readers.iter().map(|&entry| function(entry)).collect(),
                derivers: observed(case.derivers),
                signal: observed(case.signal),
            },
        )
        .expect(case.name);
        let steps: Vec<_> = path
            .steps
            .iter()
            .map(|s| (s.function.entry, &s.role))
            .collect();
        let expected: Vec<_> = case
            .steps
            .iter()
            .map(|(entry, role)| (*entry, role))
            .collect();
        assert_eq!(steps, expected, "{}", case.name);
        assert_eq!(
            (path.more, path.sound, path.tests),
            (case.more, case.sound, case.tests),
            "{}",
            case.name
        );
    }
}

fn parameter(id: &str) -> ParameterRef {
    ParameterRef {
        id: id.into(),
        page: "Page".into(),
        name: id.into(),
        scope: "track".into(),
    }
}

#[test]
fn draws_the_parameter_the_person_came_from_or_the_only_one() {
    for (name, via, related, expected) in [
        (
            "came from one of several",
            Some("b"),
            &["a", "b"][..],
            Some("b"),
        ),
        ("came from none of several", None, &["a", "b"][..], None),
        (
            "came from another function's",
            Some("c"),
            &["a", "b"][..],
            None,
        ),
        (
            "only one, loaded and responded to",
            None,
            &["a", "a"][..],
            Some("a"),
        ),
        (
            "only one, another came along",
            Some("c"),
            &["a"][..],
            Some("a"),
        ),
        ("none", Some("a"), &[][..], None),
    ] {
        let related: Vec<_> = related.iter().map(|id| parameter(id)).collect();
        let chosen = ParameterPath::choose(via, &related).map(|p| p.id.as_str());
        assert_eq!(chosen, expected, "{name}");
    }
}

#[test]
fn a_parameter_without_facts_has_no_path() {
    let facts = Facts {
        readers: Vec::new(),
        derivers: Vec::new(),
        signal: Vec::new(),
    };
    assert!(ParameterPath::through(None, parameter("a"), facts).is_none());
}
