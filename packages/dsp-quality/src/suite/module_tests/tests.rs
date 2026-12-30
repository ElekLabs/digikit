use super::*;

fn of(name: &str, status: Status) -> (String, TestResult) {
    let result = TestResult {
        test: "Shift".into(),
        name: name.into(),
        device: "dt2".into(),
        status,
        notes: Vec::new(),
    };
    ("a/b".into(), result)
}

#[test]
fn only_a_check_of_the_baseline_may_stay_unjudged() {
    let passed = |results| ModuleTests { results }.passed();
    assert!(passed(vec![
        of("a", Status::Pass),
        of("check", Status::NotJudged)
    ]));
    assert!(!passed(vec![of("a", Status::Pass), of("b", Status::Fail)]));
    assert!(!passed(vec![of("a table is missing", Status::NotJudged)]));
}
