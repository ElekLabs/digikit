use std::path::Path;

use serde_json::json;

use super::{Judged, Shows};
use crate::{
    play::{Trace, check::Heard},
    result::Status,
};

#[test]
fn a_check_that_the_voice_cannot_show_is_not_run_and_says_why() {
    let trace = Trace {
        output: vec![[0.0; 64]],
        ..Trace::default()
    };
    let heard = Heard {
        case: "one",
        module: "a/b",
        device: "dn2",
        trace: &trace,
        dir: Path::new(""),
    };
    let shows = Shows {
        words: true,
        end: false,
        right: true,
        why_not: "The voice cannot report its end",
    };
    let ends = json!({"kind": "voice-ends", "after": 0, "within": 1});
    let silent = json!({"kind": "peak", "max": 0.0});
    let note = "The voice cannot report its end: voice-ends.".to_owned();
    let judged = |checks| Judged::of(&heard, checks, &shows, 0.0).unwrap().result();
    assert!(judged(vec![silent, ends.clone()]) == (Status::Pass, vec![note.clone()]));
    assert!(judged(vec![ends]) == (Status::NotRun, vec![note]));
}
