//! Outcomes from measurements and expectations.

use super::{
    collapse::collapse,
    expectation::{Expectation, Expectations},
    measurement::{Measurement, State},
    outcome::{Candidate, Outcome, Status},
};

/// What the bounds of `expectations` say: an outcome for each check and knob that one is measured for, and a Not judged one
/// for a bound that nothing was measured for, so that it never counts as passed. `on` is what was measured, such as "a
/// machine"; `None` when nothing ran. Levels and module tests are both judged from this.
pub(crate) fn judged(
    module: &str,
    measurements: &[Measurement],
    expectations: &Expectations,
    on: Option<&str>,
) -> Vec<Candidate> {
    let mut found = judge(module, measurements, expectations);
    let missing: Vec<_> = expectations
        .expectations
        .iter()
        .filter(|e| {
            !found
                .iter()
                .any(|c| c.outcome.expectation.as_deref() == Some(e.id.as_str()))
        })
        .map(|e| unmeasured(e, on))
        .collect();
    found.extend(missing);
    collapse(found)
}

/// A bound that nothing was measured for.
fn unmeasured(expected: &Expectation, on: Option<&str>) -> Candidate {
    let value = on.map_or_else(
        || "not measured".into(),
        |on| format!("not measured for {on}"),
    );
    Candidate {
        outcome: Outcome {
            test: expected.test,
            check: expected.name(),
            knob: None,
            expectation: Some(expected.id.clone()),
            level: Some(expected.level),
            status: Status::NotJudged,
            value,
            limit: Some(expected.limit.clone()),
            over: 0.0,
            detail: String::new(),
            plot: None,
            provisional: expected.provisional,
            no_reference: false,
        },
        source: None,
        device: String::new(),
    }
}

pub(crate) fn judge(
    module: &str,
    measurements: &[Measurement],
    expectations: &Expectations,
) -> Vec<Candidate> {
    measurements
        .iter()
        .enumerate()
        .map(|(source, m)| {
            let expected = expectations
                .of(m)
                .filter(|_| m.state != State::NotApplicable);
            let exception = expected.and_then(|e| e.exception(module, m.knob.as_deref()));
            let (status, over) = match (expected, m.state) {
                (None, _) | (_, State::NotApplicable) => (Status::Info, 0.0),
                _ if exception.is_some() => (Status::Exempt, 0.0),
                (_, State::Stepped) => (Status::Stepped, 0.0),
                (_, State::Pitch) => (Status::Pitch, 0.0),
                (_, State::NotMeasured) => (Status::NotJudged, 0.0),
                (_, State::Unchanged) => (Status::Pass, 0.0),
                (Some(e), _) if e.too_small(m.share) => (Status::Pass, 0.0),
                (Some(e), State::Measured) if e.over(m.value) > 0.0 => {
                    (Status::Fail, e.over(m.value))
                }
                _ => (Status::Pass, 0.0),
            };
            Candidate {
                outcome: Outcome {
                    test: m.test,
                    check: m.check.clone(),
                    knob: m.knob.clone(),
                    expectation: expected.map(|e| e.id.clone()),
                    level: expected.map(|e| e.level),
                    status,
                    value: exception.map_or_else(|| m.text.clone(), |e| e.reason.clone()),
                    limit: expected.map(|e| e.limit.clone()),
                    over,
                    detail: m.detail.clone(),
                    plot: None,
                    provisional: expected.is_some_and(|e| e.provisional),
                    no_reference: expected.is_some_and(|e| e.unreferenced(m.knob.as_deref())),
                },
                source: Some(source),
                device: m.device.clone(),
            }
        })
        .collect()
}
