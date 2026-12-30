use serde_json::json;

use super::declaration;
use crate::plan::PlayCase;

fn case(steps: serde_json::Value) -> PlayCase {
    serde_json::from_value(json!({
        "name": "a",
        "play": {"kind": "unrepeating"},
        "steps": steps,
        "checks": [
            {"kind": "peak", "max": 1},
            {"kind": "tone-fit", "freq": 100, "amp": 1, "tol": 0.1},
            {"kind": "tone-fit", "freq": 100, "amp": 1, "tol": 0.1, "channel": "left"},
            {"kind": "same-channels"},
        ],
    }))
    .unwrap()
}

#[test]
fn a_check_with_no_channel_holds_on_every_channel() {
    let declared = declaration::of(&case(json!([{"blocks": 1, "values": []}])));
    let channels: Vec<_> = declared["check"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| check["channel"].clone())
        .collect();
    assert_eq!(
        channels,
        [
            json!("both"),
            json!("left"),
            json!("right"),
            json!("left"),
            json!(null)
        ]
    );
    assert!(declared["observe"].is_null());
}

#[test]
fn a_case_that_sets_a_mix_looks_at_the_output_after_it() {
    let declared = declaration::of(&case(json!([
        {"blocks": 1, "values": []},
        {"blocks": 1, "values": [], "mix": 0},
    ])));
    assert_eq!(declared["observe"], "master");
    assert_eq!(declared["step"][1]["mix"], 0);
    assert!(declared["mix"].is_null());
}
