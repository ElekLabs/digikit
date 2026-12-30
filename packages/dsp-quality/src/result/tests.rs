use serde_json::json;

use super::{
    Expectations, Look, Measurement, Reference, ReportSet, State, Status, Verdict, collapse, emit,
    judge,
    level::Level,
    measurement::Test,
    of_conformance,
    outcome::{Candidate, Outcome},
    read_set,
};
use crate::Format;

fn expectations() -> Expectations {
    serde_json::from_value(json!({"expectations": [
        {"id": "safe", "test": "conformance", "level": "Safe", "atMost": 0, "limit": "0"},
        {"id": "dip", "test": "knob-movement", "check": "Dropout", "level": "Clean", "atLeast": -20, "limit": "-20"},
        {"id": "click", "test": "knob-movement", "check": "Click", "level": "Smooth", "atMost": -30, "limit": "-30",
         "provisional": true, "noReference": ["start"], "exempt": [{"module": "m", "knob": "crush", "reason": "wanted"}]},
    ]}))
    .unwrap()
}

fn measurement(check: &str, knob: &str, state: State, value: f64) -> Measurement {
    Measurement {
        test: Test::KnobMovement,
        check: check.into(),
        knob: Some(knob.into()),
        state,
        value,
        text: String::new(),
        detail: String::new(),
    }
}

#[test]
fn a_sample_position_knob_is_judged_without_an_elektron_reference() {
    let found = judge(
        "m",
        &[
            measurement("Click", "START", State::Measured, 0.0),
            measurement("Click", "MIX", State::Measured, 0.0),
        ],
        &expectations(),
    );
    let got: Vec<(Status, bool, bool)> = found
        .iter()
        .map(|c| {
            (
                c.outcome.status,
                c.outcome.provisional,
                c.outcome.no_reference,
            )
        })
        .collect();
    assert_eq!(
        got,
        [(Status::Fail, true, true), (Status::Fail, true, false)]
    );
}

#[test]
fn an_expectation_judges_a_measurement() {
    use State::{Measured, NotMeasured, Stepped, Unchanged};
    let table = [
        ("Click", "a", Measured, 8.0, Status::Fail, 38.0),
        ("Click", "a", Measured, -30.0, Status::Pass, 0.0),
        ("Click", "a", Unchanged, -10.0, Status::Pass, 0.0),
        ("Click", "a", NotMeasured, 0.0, Status::NotJudged, 0.0),
        ("Click", "a", Stepped, 0.0, Status::Stepped, 0.0),
        ("Click", "crush", Measured, 8.0, Status::Exempt, 0.0),
        ("Dropout", "a", Measured, -40.0, Status::Fail, 20.0),
        ("Dropout", "a", Measured, -3.0, Status::Pass, 0.0),
        ("Loudness", "a", Measured, 3.0, Status::Info, 0.0),
    ];
    for (check, knob, state, value, status, over) in table {
        let found = judge(
            "m",
            &[measurement(check, knob, state, value)],
            &expectations(),
        );
        let outcome = &found[0].outcome;
        assert_eq!(
            (outcome.status, outcome.over),
            (status, over),
            "{check} {knob} {value}"
        );
    }
}

fn outcome(level: Level, knob: &str, status: Status, over: f64) -> Outcome {
    Outcome {
        test: Test::KnobMovement,
        check: "c".into(),
        knob: Some(knob.into()),
        expectation: None,
        level: Some(level),
        status,
        value: String::new(),
        limit: None,
        over,
        detail: String::new(),
        plot: None,
        provisional: false,
        no_reference: false,
    }
}

#[test]
fn a_level_passes_only_with_a_pass_and_no_failure() {
    use Level::{Clean, Safe, Smooth};
    use Status::{Fail, NotDeclared, NotJudged, Pass, Stepped};
    type Case = (&'static [(Level, Status)], bool, [Status; 4], Option<Level>);
    let table: [Case; 6] = [
        (
            &[],
            true,
            [NotJudged, NotJudged, NotJudged, NotDeclared],
            None,
        ),
        (
            &[(Safe, Pass), (Clean, Pass), (Smooth, Pass)],
            true,
            [Pass, Pass, Pass, NotDeclared],
            Some(Smooth),
        ),
        // what was not judged is no pass, and a level over it is not reached
        (
            &[(Safe, Pass), (Clean, NotJudged), (Smooth, Pass)],
            true,
            [Pass, NotJudged, Pass, NotDeclared],
            Some(Safe),
        ),
        (
            &[(Safe, Pass), (Clean, Pass), (Clean, Fail), (Smooth, Pass)],
            true,
            [Pass, Fail, Pass, NotDeclared],
            Some(Safe),
        ),
        (
            &[(Safe, Fail), (Smooth, Stepped)],
            true,
            [Fail, NotJudged, NotJudged, NotDeclared],
            None,
        ),
        // a device did not run
        (
            &[(Safe, Pass), (Clean, Pass)],
            false,
            [NotJudged, NotJudged, NotJudged, NotDeclared],
            None,
        ),
    ];
    for (found, complete, statuses, reached) in table {
        let outcomes: Vec<Outcome> = found
            .iter()
            .map(|&(level, status)| outcome(level, "k", status, 0.0))
            .collect();
        let verdict = Verdict::of(&outcomes, &expectations(), complete);
        let got: Vec<Status> = verdict.levels.iter().map(|l| l.status).collect();
        assert_eq!(
            (got.as_slice(), verdict.reached),
            (&statuses[..], reached),
            "{found:?}"
        );
    }
}

#[test]
fn one_outcome_for_each_check_and_knob_with_the_worst_failure_first() {
    let found = collapse(
        [
            outcome(Level::Smooth, "a", Status::Pass, 0.0),
            outcome(Level::Smooth, "b", Status::Fail, 3.0),
            outcome(Level::Smooth, "a", Status::Fail, 9.0),
            outcome(Level::Smooth, "a", Status::Fail, 5.0),
            outcome(Level::Clean, "c", Status::Fail, 1.0),
            outcome(Level::Smooth, "d", Status::NotJudged, 0.0),
            outcome(Level::Smooth, "d", Status::Pass, 0.0),
        ]
        .into_iter()
        .enumerate()
        .map(|(source, outcome)| Candidate { outcome, source })
        .collect(),
    );
    let got: Vec<(&str, Status, f64)> = found
        .iter()
        .map(|c| {
            let o = &c.outcome;
            (o.knob.as_deref().unwrap(), o.status, o.over)
        })
        .collect();
    assert_eq!(
        got,
        [
            ("c", Status::Fail, 1.0),
            ("a", Status::Fail, 9.0),
            ("b", Status::Fail, 3.0),
            ("d", Status::Pass, 0.0),
        ]
    );
}

#[test]
fn conformance_counts_failed_cases_and_a_run_that_did_not_start_is_not_measured() {
    use State::{Measured, NotMeasured};
    let table = [
        (Err("no core".to_string()), vec![(NotMeasured, 0.0)]),
        (
            Ok(json!({"status": "error", "cases": [], "message": "no matrix"})),
            vec![(NotMeasured, 0.0)],
        ),
        (
            Ok(json!({"cases": [
                {"status": "pass", "checks": [{"kind": "hook health", "ok": true}]},
                {"status": "fail", "checks": [{"kind": "hook health", "ok": false, "message": "m"}]},
            ]})),
            vec![(Measured, 1.0)],
        ),
        (
            Ok(json!({"cases": [
                {"status": "pass", "checks": [{"kind": "hook health", "ok": true}]},
                {"status": "error", "message": "stopped", "checks": []},
            ]})),
            vec![(Measured, 0.0), (NotMeasured, 0.0)],
        ),
    ];
    for (result, expected) in table {
        let got: Vec<(State, f64)> = of_conformance("dn2", &result)
            .iter()
            .map(|m| (m.state, m.value))
            .collect();
        assert_eq!(got, expected, "{result:?}");
    }
}

#[test]
fn the_stock_reference_is_the_stated_worst_value() {
    let found = Reference::of(&json!({"worst": {"click": {"db": -40.0}, "zipper": null}}));
    assert_eq!((found.click, found.zipper), (Some(-40.0), None));
}

#[test]
fn a_page_holds_the_data_and_only_a_theme_id_goes_into_it() {
    let set = ReportSet::new(Vec::new());
    let template = "<html data-theme=\"__DSP_THEME__\" data-palette=\"__DSP_PALETTE__\"><script type=\"application/json\">__DSP_REPORT_DATA__</script>";
    let page = emit(&set, Format::Html, Some(template), Look::default()).unwrap();
    assert!(page.contains("data-palette=\"lavender\""));
    let data = emit(&set, Format::Json, None, Look::default()).unwrap();
    assert!(read_set(data.as_bytes()).is_ok());
    assert!(read_set(br#"{"schema":"other"}"#).is_err());
    let bad = Look {
        theme: "\"><script>",
        palette: "lavender",
    };
    assert!(emit(&set, Format::Html, Some(template), bad).is_err());
}
