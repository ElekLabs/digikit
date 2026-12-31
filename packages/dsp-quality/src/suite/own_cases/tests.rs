use serde_json::{Value, json};

use super::OwnCases;
use crate::{
    control::Control,
    motion::{
        ParameterPath,
        tests::{Fake, knob, segments},
    },
    plan::{PlayCase, TestPlan, read_plans},
    result::{Measurement, Status},
    subject::Subject,
};

fn plan(baseline: bool, cases: Value) -> Value {
    json!({"schema": "dk.dsp-plan/1", "name": "Own", "module": "a/b", "device": "dn2", "quick": true,
        "baseline": baseline, "cases": cases})
}

fn bound(check: &str, level: &str, at_most: f64) -> Value {
    json!({"check": check, "level": level, "atMost": at_most, "limit": format!("{at_most} dB")})
}

fn moving(parameter: &str, limit: f64) -> Value {
    json!({"kind": "move", "parameter": parameter, "play": [{"kind": "chord"}], "course": segments(false),
        "retrigger": 0.25, "expect": [bound("click", "Smooth", limit)]})
}

fn plans(plans: &[Value]) -> Vec<TestPlan> {
    read_plans(&serde_json::to_vec(plans).unwrap()).unwrap()
}

fn statuses(
    subject: Result<&dyn Subject, &str>,
    plans: &[TestPlan],
) -> Vec<(String, Status, usize)> {
    let control = Control::new();
    let measured: [Measurement; 0] = [];
    let play = |case: &PlayCase| match case.name.as_str() {
        "bad" => Ok((Status::Fail, vec!["peak: too loud".to_owned()])),
        "cannot" => Err("no core".to_owned()),
        _ => Ok((Status::Pass, Vec::new())),
    };
    OwnCases {
        module: "a/b",
        device: "dn2",
        subject,
        measured: &measured,
        play: &play,
        path: ParameterPath::Raw,
        threads: 1,
        control: &control,
    }
    .run(plans.iter())
    .unwrap()
    .into_iter()
    .map(|r| (r.name, r.status, r.notes.len()))
    .collect()
}

#[test]
fn each_case_of_a_module_test_passes_fails_or_is_not_judged_by_itself() {
    use Status::{Fail, NotJudged, Pass};
    let play = |name: &str| {
        json!({"kind": "play", "name": name, "play": {"kind": "sine", "hz": 440.0, "amp": 0.5},
            "steps": [{"blocks": 1, "values": []}], "checks": []})
    };
    let tests = plans(&[
        plan(true, json!([play("of the baseline")])),
        plan(
            false,
            // two cases move one knob, each with its own bound
            json!([
                moving("gain", -30.0),
                moving("gain", 100.0),
                moving("nothing", -30.0),
                moving("no knob", -30.0),
                {"kind": "check", "expect": [bound("clipping", "Clean", 0.0)]},
                play("good"),
                play("bad"),
                play("cannot"),
            ]),
        ),
    ]);
    let fake = Fake(vec![knob("gain"), knob("nothing")]);
    let expected = [
        ("move gain", Fail, 1),
        ("move gain", Pass, 0),
        ("move nothing", NotJudged, 1),
        ("move no knob", NotJudged, 1),
        ("check", NotJudged, 1),
        ("good", Pass, 0),
        ("bad", Fail, 1),
        ("cannot", NotJudged, 1),
    ];
    let expected = expected.map(|(name, status, notes)| (name.to_owned(), status, notes));
    assert_eq!(statuses(Ok(&fake), &tests), expected);
}

#[test]
fn a_module_that_does_not_run_has_no_judged_movement() {
    let tests = plans(&[plan(false, json!([moving("gain", -30.0)]))]);
    let found = statuses(Err("a/b on dn2: no build"), &tests);
    assert_eq!(found, [("move gain".to_owned(), Status::NotJudged, 1)]);
}
