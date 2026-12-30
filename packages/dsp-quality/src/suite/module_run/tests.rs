use super::moves;
use crate::plan::read_plans;

fn plan(baseline: bool, parameter: &str) -> String {
    format!(
        r#"{{"schema":"dk.dsp-plan/1","name":"T","module":"a/b","device":"dn2","quick":true,"baseline":{baseline},
            "cases":[{{"kind":"move","parameter":"{parameter}","play":[],"course":[],"retrigger":0.25,"expect":[]}}]}}"#
    )
}

#[test]
fn the_levels_come_from_the_movements_of_the_baseline_alone() {
    let plans = read_plans(format!("[{},{}]", plan(false, "own"), plan(true, "base")).as_bytes());
    let found = moves(&plans.unwrap(), "a/b", "dn2").unwrap();
    assert_eq!(
        found.iter().map(|m| &m.parameter).collect::<Vec<_>>(),
        ["base"]
    );
    let own = read_plans(format!("[{}]", plan(false, "own")).as_bytes()).unwrap();
    assert!(moves(&own, "a/b", "dn2").is_err());
}
