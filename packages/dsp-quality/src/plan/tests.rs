use serde_json::{Value, json};

use super::read_plans;

/// The plans that the builders of `packages/dsp-test` make, with every kind of case, movement, sound and check.
const FIXTURE: &str = include_str!("../../../../tests/fixtures/dsp-plan/all.plan.json");

/// JavaScript writes `2` where Rust writes `2.0`.
fn numbers(value: Value) -> Value {
    match value {
        Value::Number(n) => json!(n.as_f64()),
        Value::Array(items) => items.into_iter().map(numbers).collect(),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(name, value)| (name, numbers(value)))
                .collect(),
        ),
        other => other,
    }
}

#[test]
fn a_plan_of_the_builders_is_read_whole() {
    let plans = read_plans(FIXTURE.as_bytes()).unwrap();
    // a field that one side has and the other does not is refused, or lost on the way back
    assert_eq!(
        numbers(serde_json::to_value(&plans).unwrap()),
        numbers(serde_json::from_str(FIXTURE).unwrap())
    );
}
