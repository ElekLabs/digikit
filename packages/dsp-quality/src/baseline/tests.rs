use super::*;
use starts::Start;

#[test]
fn hook_failure_does_not_pass_unexecuted_peak_and_budget_checks() {
    let case = Case {
        group: "signals",
        name: "silence".into(),
        signal: matrix::Signal::Silence,
        blocks: 24,
        words: matrix::Words::All(0),
        toggle: None,
        any_start: false,
    };
    let trace = Trace {
        blocks: 1,
        hook_failure: Some("adapter refused the first block".into()),
        ..Trace::default()
    };
    let checks = report_checks(&case, "fixture", &trace, 30_000);
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0]["kind"], "hook health");
    assert_eq!(checks[0]["ok"], false);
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
    assert_eq!(starts::judge(&mut first, vec![(Start::OffAndOn, later)]), None);
    assert_eq!(first.hook_failure.unwrap(), "after off and on: Block 1 (stray)");
    assert_eq!(first.master_failure.unwrap(), "after off and on: Master sample 0");
    assert_eq!(
        first.budget_failure.unwrap(),
        "after off and on: Block 0 used 9 instructions"
    );
}
