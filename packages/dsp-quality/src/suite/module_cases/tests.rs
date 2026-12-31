use super::*;

fn of(name: &str, status: Status) -> (String, TestResult) {
    let result = TestResult {
        test: "Shift".into(),
        name: name.into(),
        device: "dt2".into(),
        status,
        notes: Vec::new(),
        needs_baseline: false,
    };
    ("a/b".into(), result)
}

#[test]
fn only_a_check_of_the_baseline_may_stay_unjudged() {
    let passed = |results| ModuleCases::of(results).passed();
    let mut check = of("check", Status::NotJudged);
    check.1.needs_baseline = true;
    assert!(passed(vec![of("a", Status::Pass), check]));
    assert!(!passed(vec![of("a", Status::Pass), of("b", Status::Fail)]));
    // a play that did not run, whatever its name
    assert!(!passed(vec![of("check", Status::NotJudged)]));
}
