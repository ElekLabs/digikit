use super::*;
use serde_json::Value;
use starts::Start;

fn silence(blocks: usize, any_start: bool) -> Case {
    Case {
        group: "signals",
        name: "silence".into(),
        signal: matrix::Signal::Silence,
        blocks,
        words: matrix::Words::All(0),
        toggle: None,
        any_start,
    }
}

/// The `ok` of each check: true, false, or null for one that was not judged.
fn oks(checks: &[Value]) -> Vec<(&str, Value)> {
    checks
        .iter()
        .map(|check| (check["kind"].as_str().unwrap(), check["ok"].clone()))
        .collect()
}

#[test]
fn a_rule_that_a_stopped_play_did_not_see_is_not_judged() {
    let trace = Trace {
        blocks: 1,
        health_blocks: 1,
        hook_failure: Some("adapter refused the first block".into()),
        ..Trace::default()
    };
    let checks = report_checks(&silence(24, true), "fixture", &trace, None, 30_000);
    assert_eq!(
        oks(&checks),
        [
            (HOOK_HEALTH, json!(false)),
            (MASTER_PEAK, json!(null)),
            (INSTRUCTION_BUDGET, json!(null)),
            (ANY_START, json!(null)),
        ]
    );
    assert!(
        checks[3]["message"]
            .as_str()
            .unwrap()
            .starts_with("Not judged: a rule broke"),
        "{checks:?}"
    );
}

#[test]
fn a_later_start_that_stops_leaves_the_other_rules_not_judged() {
    let all = |level| Trace {
        health_blocks: 2,
        master_blocks: 2,
        budget_blocks: 2,
        ..played(level, 300)
    };
    let mut first = all(0.5);
    let stopped = Trace {
        health_blocks: 1,
        hook_failure: Some("Block 0 (stray)".into()),
        ..Trace::default()
    };
    let difference = starts::judge(&mut first, vec![(Start::OffAndOn, stopped)]);
    let checks = report_checks(
        &silence(2, true),
        "fixture",
        &first,
        difference.as_deref(),
        30_000,
    );
    assert_eq!(
        oks(&checks),
        [
            (HOOK_HEALTH, json!(false)),
            (MASTER_PEAK, json!(null)),
            (INSTRUCTION_BUDGET, json!(null)),
            (ANY_START, json!(null)),
        ]
    );
}

fn played(level: f32, worst: u64) -> Trace {
    Trace {
        masters: vec![[level; 64]; 2],
        steady: Some(worst),
        ..Trace::default()
    }
}

#[test]
fn a_later_start_must_give_the_output_of_the_first() {
    let mut first = played(0.5, 300);
    let later = vec![
        (Start::OffAndOn, played(0.5, 400)),
        (Start::OverLeftovers, played(0.25, 300)),
    ];
    let failure = starts::judge(&mut first, later).unwrap();
    assert!(
        failure.contains("block 0 sample 0 is 0.5 on the first start and 0.25 over the words of"),
        "{failure}"
    );
    assert_eq!(first.steady, Some(400));
    let mut same = played(0.5, 300);
    let again = vec![(Start::OffAndOn, played(0.5, 300))];
    assert_eq!(starts::judge(&mut same, again), None);
}

#[test]
fn a_later_start_is_held_to_every_rule_of_the_first() {
    let mut first = played(0.5, 300);
    let later = Trace {
        hook_failure: Some("Block 1 (stray)".into()),
        master_failure: Some("Master sample 0".into()),
        budget_failure: Some("Block 0 used 9 instructions".into()),
        ..Trace::default()
    };
    assert_eq!(
        starts::judge(&mut first, vec![(Start::OffAndOn, later)]),
        None
    );
    assert_eq!(
        first.hook_failure.unwrap(),
        "after off and on: Block 1 (stray)"
    );
    assert_eq!(
        first.master_failure.unwrap(),
        "after off and on: Master sample 0"
    );
    assert_eq!(
        first.budget_failure.unwrap(),
        "after off and on: Block 0 used 9 instructions"
    );
}
